//! The way the picture takes to Android's screen, on the one surface the
//! player has (lib/app/picture_health.dart, `_chooseAndroidOutput`): drawn
//! by libmpv, or straight from MediaCodec into the surface
//! (`vo=mediacodec_embed`), which costs no GPU pass per frame and shows an
//! HDR picture as HDR. `lumtub_player::direct_output` decides; the choice
//! is made on the event thread as a picture is configured, and again when
//! something changed that only libmpv can draw.
//!
//! The warm light over a picture that goes straight there is the display
//! hardware's own, on a layer of its own, where the hardware has one
//! (Android 16); elsewhere it keeps a standard-range picture with libmpv,
//! and an HDR picture goes without it.
//!
//! MediaCodec is set up with the surface it decodes into, so the video
//! track is closed while the output changes. libmpv draws nothing on such a
//! surface: the page draws the subtitles then (event `direct`).

use std::time::{Duration, Instant};

use lumtub_player::direct_output::{self, DecoderWatch, Device, HdrKinds, Picture};
use lumtub_player::dynamic_range::is_hdr_transfer;
use lumtub_player::hw_decode::Decoders;
use nsh_android::jni::JNIEnv;
use nsh_android::jni::errors::Error;
use nsh_android::jni::objects::{GlobalRef, JClass, JString, JValue};
use serde_json::json;

use crate::android_java::{app_context, class};
use crate::android_picture::PictureBox;
use crate::mpv::Mpv;
use crate::player::{Emit, Moment};

/// The app's Java that answers for the device.
const HARDWARE: &str = "io.github.lumtub.nsh.VideoHardware";
/// libmpv's own video outputs, in the order tried (`androidVideoOutput`).
const DRAWN: &str = "gpu-next,gpu";
/// The output MediaCodec decodes into.
pub(crate) const STRAIGHT: &str = "mediacodec_embed";
/// The decoder for each: zero-copy hands libmpv RGB the phone's driver
/// made, on some phones already mapped to standard range, which libmpv then
/// maps again; copied back, libmpv converts an HDR picture itself.
const ZERO_COPY: &str = "mediacodec";
const COPY_BACK: &str = "mediacodec-copy";
/// How long a screenshot waits for libmpv to draw the picture.
const SHOT_WAIT: Duration = Duration::from_secs(3);
/// The warm light is on from this much on.
const WARM: f64 = 0.001;

/// A screenshot asked for while the picture goes straight to the screen,
/// where libmpv has none to save.
struct Shot {
    path: String,
    until: Instant,
}

/// The surface the picture goes to, while there is one, and its way there.
pub(crate) struct Output {
    surface: Option<GlobalRef>,
    size: (i32, i32),
    picture: PictureBox,
    /// Whether the screen's hardware warms a layer; none before it was asked.
    warms: Option<bool>,
    /// That layer's surface, while the picture goes there.
    warmed: Option<GlobalRef>,
    emit: Emit,
    straight: bool,
    /// libmpv draws the rest of this video.
    stays: bool,
    /// MediaCodec was opened again for this video.
    reopened: bool,
    /// The decoder is one chosen here, not Settings'.
    decoder_chosen: bool,
    /// Only the sound plays.
    audio_only: bool,
    /// The chat flies over the picture, drawn by libmpv.
    bullets: bool,
    /// Something changed that may need libmpv.
    changed: bool,
    watch: Option<DecoderWatch>,
    shot: Option<Shot>,
}

impl Output {
    pub(crate) fn new(picture: PictureBox, emit: Emit) -> Self {
        Self {
            surface: None,
            size: (1, 1),
            picture,
            warms: None,
            warmed: None,
            emit,
            straight: false,
            stays: false,
            reopened: false,
            decoder_chosen: false,
            audio_only: false,
            bullets: false,
            changed: false,
            watch: None,
            shot: None,
        }
    }

    pub(crate) fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// Hands libmpv [surface] of [size] pixels.
    pub(crate) fn attach(&mut self, mpv: &Mpv, surface: GlobalRef, size: (i32, i32)) {
        self.surface = Some(surface);
        self.size = (size.0.max(1), size.1.max(1));
        self.show(mpv, self.straight);
    }

    /// Takes the surface back from libmpv, before it is destroyed.
    pub(crate) fn detach(&mut self, mpv: &Mpv) {
        if self.surface.is_none() {
            return;
        }
        if self.straight {
            mpv.set_property("vid", "no");
        }
        mpv.set_property("vo", "null");
        mpv.set_property("wid", "0");
        self.surface = None;
        self.cool();
    }

    /// The surface is [size] pixels now.
    pub(crate) fn resize(&mut self, mpv: &Mpv, size: (i32, i32)) {
        let size = (size.0.max(1), size.1.max(1));
        if self.surface.is_some() && size != self.size {
            self.size = size;
            self.set_size(mpv);
        }
    }

    fn set_size(&self, mpv: &Mpv) {
        let (width, height) = self.size;
        mpv.set_property("android-surface-size", &format!("{width}x{height}"));
    }

    /// Opens the video output on the surface, as `widListener` does: the
    /// output off, then the size, the surface and the output again, the
    /// closed video [track] after them, then a seek to where it is so a
    /// paused picture shows.
    fn show(&mut self, mpv: &Mpv, track: bool) {
        if self.surface.is_some() {
            mpv.set_property("vo", "null");
            self.warm();
        }
        if let Some(surface) = self.warmed.as_ref().or(self.surface.as_ref()) {
            self.set_size(mpv);
            mpv.set_property("wid", &(surface.as_obj().as_raw() as i64).to_string());
            mpv.set_property("vo", if self.straight { STRAIGHT } else { DRAWN });
        } else if self.straight {
            // MediaCodec waits for its surface.
            return;
        }
        if track && !self.audio_only {
            mpv.set_property("vid", "auto");
        }
        if let Some(at) = mpv.double("time-pos") {
            mpv.command(&["seek", &format!("{at:.3}"), "absolute"]);
        }
    }

    /// Whether the picture is to go to the layer the hardware warms.
    fn warming(&mut self) -> bool {
        self.straight && crate::warm::warmth() > WARM && self.hardware_warms()
    }

    fn hardware_warms(&mut self) -> bool {
        *self.warms.get_or_insert_with(|| self.picture.warms())
    }

    /// Readies the layer a warm picture goes to, or takes away the one it
    /// left. A layer refused is not asked for again.
    fn warm(&mut self) {
        if !self.warming() {
            return self.cool();
        }
        self.warmed = self.picture.warm(crate::warm::lamp(crate::warm::warmth()));
        if self.warmed.is_none() {
            self.warms = Some(false);
            self.changed = true;
        }
    }

    fn cool(&mut self) {
        if self.warmed.take().is_some() {
            self.picture.unwarm();
        }
    }

    /// A new video opens: Settings' decoder comes back, and an output that
    /// goes straight to the screen is kept until the picture says no.
    pub(crate) fn opened(&mut self, mpv: &Mpv) {
        self.stays = false;
        self.reopened = false;
        self.watch = None;
        self.shot = None;
        if !self.straight && std::mem::take(&mut self.decoder_chosen) {
            mpv.set_property("hwdec", &crate::playback::settings().decoders());
        }
    }

    /// Notes the player's command [name], before it runs.
    pub(crate) fn note(&mut self, name: &str, args: &serde_json::Value) {
        let on = args.get("on").and_then(serde_json::Value::as_bool) == Some(true);
        match name {
            "audioOnly" => self.audio_only = on,
            "danmaku" => self.bullets = on,
            "tune" | "picture" | "fit" => {}
            _ => return,
        }
        self.changed = true;
    }

    /// Takes the screenshot of [args] once libmpv draws the picture, which
    /// goes back to the screen after it; false when libmpv draws it now.
    pub(crate) fn shoot(&mut self, args: &serde_json::Value) -> bool {
        let Some(path) = crate::player::screenshot_path(args).filter(|_| self.straight) else {
            return false;
        };
        self.shot = Some(Shot {
            path: path.to_owned(),
            until: Instant::now() + SHOT_WAIT,
        });
        self.changed = true;
        true
    }

    /// The event thread's side: a picture was configured, or time passed.
    pub(crate) fn told(&mut self, mpv: &Mpv, moment: Moment) {
        match moment {
            Moment::Reconfigured => self.choose(mpv),
            Moment::Passing { playing } => self.pass(mpv, playing),
        }
    }

    fn choose(&mut self, mpv: &Mpv) {
        let transfer = transfer(mpv);
        if self.surface.is_none() || transfer.is_empty() {
            return;
        }
        if self.straight {
            return self.review(mpv, &transfer);
        }
        let decoder = decoder(mpv);
        // libmpv gives up on MediaCodec for the rest of a video after an
        // error, such as a decoder the system took in the background.
        let again = decoder == "no" && !self.reopened && in_hardware(mpv);
        if !again && !decoder.starts_with(ZERO_COPY) {
            return;
        }
        self.reopened |= again;
        if !self.stays && self.goes_straight(mpv, &transfer) {
            crate::app_info!("player: MediaCodec decodes into the screen's surface ({transfer})");
            self.go(mpv, true, ZERO_COPY);
        } else if again || (decoder == ZERO_COPY && is_hdr_transfer(&transfer)) {
            crate::app_info!("player: MediaCodec with copy-back ({transfer})");
            self.decoder_chosen = true;
            mpv.set_property("hwdec", COPY_BACK);
        }
    }

    /// Gives a picture going straight to the screen its shape, or back to
    /// libmpv where that has to draw it now.
    fn review(&mut self, mpv: &Mpv, transfer: &str) {
        if self.goes_straight(mpv, transfer) {
            self.reshape(mpv);
            if self.warmed.is_some() {
                // White again too: leaving the layer costs a decoder restart.
                self.picture.warm(crate::warm::lamp(crate::warm::warmth()));
            } else if self.surface.is_some() && self.warming() {
                self.go(mpv, true, ZERO_COPY);
            }
            return;
        }
        crate::app_info!("player: libmpv draws the picture again");
        // Copied back, libmpv converts an HDR picture's colours itself.
        let decoder = if is_hdr_transfer(transfer) {
            COPY_BACK.to_owned()
        } else {
            crate::playback::settings().decoders()
        };
        self.leave(mpv, &decoder);
    }

    fn pass(&mut self, mpv: &Mpv, playing: bool) {
        if std::mem::take(&mut self.changed) && self.straight {
            self.review(mpv, &transfer(mpv));
        }
        if self.straight && playing && !self.audio_only && self.surface.is_some() {
            let now = Instant::now();
            let watch = self.watch.get_or_insert_with(|| DecoderWatch::new(now));
            if watch.failed(now, || decoder(mpv)) {
                crate::app_warn!("player: MediaCodec did not open on the screen's surface");
                self.leave(mpv, COPY_BACK);
            }
        }
        if let Some(shot) = &self.shot
            && !self.straight
        {
            let taken = mpv.command(&["screenshot-to-file", &shot.path, "video"]);
            if taken || Instant::now() >= shot.until {
                self.shot = None;
                self.stays = false;
                self.choose(mpv);
            }
        }
    }

    fn goes_straight(&mut self, mpv: &Mpv, transfer: &str) -> bool {
        let unlit = crate::warm::warmth() <= WARM || self.hardware_warms();
        goes_straight(transfer, self.drawn(mpv), unlit)
    }

    /// Whether something only libmpv can do is on.
    fn drawn(&self, mpv: &Mpv) -> bool {
        self.bullets
            || self.shot.is_some()
            || crate::playback::settings().hwdec == "no"
            || mpv.string("vf", 256).is_some_and(|f| !f.is_empty())
            || mpv.int64("video-rotate").unwrap_or(0) != 0
            || mpv.int64("video-params/rotate").unwrap_or(0) != 0
            || mpv.double("video-zoom").unwrap_or(0.0).abs() > 0.001
            || mpv.string("video-unscaled", 16).as_deref() == Some("yes")
    }

    /// libmpv draws the rest of this video, decoded by [decoder].
    fn leave(&mut self, mpv: &Mpv, decoder: &str) {
        self.stays = true;
        self.go(mpv, false, decoder);
    }

    /// Moves the picture to the other output, decoded by [decoder].
    fn go(&mut self, mpv: &Mpv, straight: bool, decoder: &str) {
        self.straight = straight;
        self.decoder_chosen = true;
        self.watch = None;
        mpv.set_property("vid", "no");
        mpv.set_property("hwdec", decoder);
        self.reshape(mpv);
        self.show(mpv, true);
        (self.emit)("direct", json!({"on": straight}));
    }

    fn reshape(&self, mpv: &Mpv) {
        let stretched = mpv.string("keepaspect", 8).as_deref() == Some("no");
        let aspect = crate::player::shown_aspect(mpv).filter(|_| self.straight && !stretched);
        let covers = mpv.double("panscan").unwrap_or(0.0) > 0.5;
        self.picture.shape(aspect.unwrap_or(0.0), covers);
    }
}

/// libmpv's name for the picture's transfer, empty before a picture.
fn transfer(mpv: &Mpv) -> String {
    mpv.string("video-params/gamma", 32).unwrap_or_default()
}

/// The decoder in use: `no` in software, empty before one opened.
fn decoder(mpv: &Mpv) -> String {
    mpv.string("hwdec-current", 64).unwrap_or_default()
}

/// Whether the phone decodes the playing video's codec in hardware.
fn in_hardware(mpv: &Mpv) -> bool {
    ["video-format", "current-tracks/video/codec"]
        .iter()
        .find_map(|name| mpv.string(name, 64))
        .is_some_and(|codec| crate::formats::in_hardware(&codec))
}

/// Whether a picture of [transfer] goes straight to the screen: nothing on
/// that only libmpv draws ([drawn]), the warm light off or the hardware's
/// own ([unlit]).
fn goes_straight(transfer: &str, drawn: bool, unlit: bool) -> bool {
    // Between two videos there is no picture to judge by.
    if transfer.is_empty() {
        return !drawn;
    }
    let chosen = crate::playback::settings();
    let picture = Picture {
        transfer,
        drawn,
        adjusted: chosen.deband
            || chosen.interpolation
            || (chosen.upscaling != crate::upscale::TIERS[0]
                && crate::formats::upscaling_allowed())
            || crate::tuning::tuning().needs_drawing()
            || !unlit,
    };
    let kinds = if is_hdr_transfer(transfer) {
        hdr_kinds()
    } else {
        HdrKinds::default()
    };
    direct_output::goes_straight(picture, device(), kinds)
}

fn device() -> Device {
    Device {
        sdk: crate::system_access::android_level(),
        tv: crate::tv::is_tv(),
    }
}

/// [ask] of the app's [HARDWARE] class, none after a Java exception.
fn asked<T>(ask: impl FnOnce(&mut JNIEnv<'_>, &JClass<'_>) -> Result<T, Error>) -> Option<T> {
    nsh_android::with_env(|env| {
        let hardware = class(env, HARDWARE)?;
        ask(env, &hardware)
    })
    .inspect_err(|err| crate::app_warn!("player: the phone did not say what it decodes: {err}"))
    .ok()
}

/// The HDR this screen shows as HDR now, on an Android that does.
pub(crate) fn hdr_kinds() -> HdrKinds {
    if !device().shows_hdr() {
        return HdrKinds::default();
    }
    let kinds = asked(|env, hardware| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        env.call_static_method(
            hardware,
            "hdrKinds",
            "(Landroid/content/Context;)I",
            &[JValue::Object(&context)],
        )?
        .i()
    })
    .unwrap_or(0);
    HdrKinds {
        pq: kinds & 1 != 0,
        hlg: kinds & 2 != 0,
    }
}

/// The pictures a second the screen shows now.
pub(crate) fn refresh_rate() -> Option<f64> {
    asked(|env, _| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let name = env.new_string("display")?;
        let displays = env
            .call_method(
                &context,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let display = env
            .call_method(
                &displays,
                "getDisplay",
                "(I)Landroid/view/Display;",
                &[JValue::Int(0)],
            )?
            .l()?;
        env.call_method(&display, "getRefreshRate", "()F", &[])?.f()
    })
    .map(f64::from)
    .filter(|rate| *rate > 0.0)
}

/// The display's size in physical pixels.
pub(crate) fn display_size() -> Option<[u32; 2]> {
    let packed = asked(|env, hardware| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        env.call_static_method(
            hardware,
            "displaySize",
            "(Landroid/content/Context;)J",
            &[JValue::Object(&context)],
        )?
        .j()
    })?;
    let size = [(packed >> 32) as u32, packed as u32];
    size.iter().all(|side| *side > 0).then_some(size)
}

/// How much brighter than standard white the screen shows now; none where
/// the system does not say.
pub(crate) fn hdr_ratio() -> Option<f64> {
    asked(|env, hardware| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        env.call_static_method(
            hardware,
            "hdrRatio",
            "(Landroid/content/Context;)F",
            &[JValue::Object(&context)],
        )?
        .f()
    })
    .map(f64::from)
    .filter(|ratio| *ratio > 0.0)
}

/// What the phone decodes in hardware, as the desktop builds ask their GPU
/// (`hardwareDecoders`): the automatic codecs follow it.
pub(crate) fn decoders() -> Option<Decoders> {
    asked(|env, hardware| {
        let name = env
            .call_static_method(hardware, "name", "()Ljava/lang/String;", &[])?
            .l()?;
        let adapter = env.get_string(&JString::from(name))?.into();
        let mut tallest = |mime: &str| -> Result<u32, Error> {
            let mime = env.new_string(mime)?;
            let height = env
                .call_static_method(
                    hardware,
                    "tallest",
                    "(Ljava/lang/String;)I",
                    &[JValue::Object(&mime)],
                )?
                .i()?;
            Ok(u32::try_from(height).unwrap_or(0))
        };
        Ok(Decoders {
            adapter,
            h264: tallest("video/avc")?,
            vp9: tallest("video/x-vnd.on2.vp9")?,
            av1: tallest("video/av01")?,
        })
    })
}
