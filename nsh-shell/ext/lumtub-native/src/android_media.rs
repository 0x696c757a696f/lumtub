//! The system's media controls on Android, as the Flutter app has them
//! (android/.../PlaybackService.kt, lib/windows_shell.dart): the media
//! notification, a MediaSession for the lock screen, headphones, Bluetooth
//! and the picture-in-picture window, and a foreground service that keeps
//! the sound playing while the app is in the background. The Java half is
//! `io.github.lumtub.nsh.PlaybackService` (nsh-shell/android/java); its
//! buttons come back as broadcasts: play, pause and seeks act on libmpv
//! straight away, next and previous go to the page (`button` event).
//!
//! Picture in picture (`io.github.lumtub.nsh.Pip`) starts and ends as the
//! activity says; that comes back as a broadcast too, which becomes the
//! player's `pip` event.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use lumtub_player::sound_held::{SoundHeld, SoundNotice};
use nsh_android::jni::JNIEnv;
use nsh_android::jni::objects::{GlobalRef, JObject, JString, JValue};
use nsh_android::receiver::{self, Receiver};
use nsh_core::JsonValue;
use serde_json::json;

use crate::android_java::{app_context, class};
use crate::mpv::Mpv;
use crate::player::{Controls, Emit, Shown};

const SERVICE: &str = "io.github.lumtub.nsh.PlaybackService";
const BUTTON: &str = "io.github.lumtub.nsh.BUTTON";
const PIP: &str = "io.github.lumtub.nsh.PIP";
/// The most of a thumbnail fetched for the notification.
const MAX_ARTWORK: usize = 8 << 20;
const NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";

/// Android 13 shows the notification only once allowed: asked the first
/// time a video plays, once a run (MainActivity.askForNotifications).
static ASKED: AtomicBool = AtomicBool::new(false);

/// What the notification shows.
#[derive(Debug, Default, Clone, PartialEq)]
struct Now {
    shown: Shown,
    status: &'static str,
    /// In ms.
    position: i64,
    duration: i64,
    /// The speed chosen, which the lock screen counts on with.
    rate: f64,
}

/// The media notification and session for one player.
pub(crate) struct MediaControls {
    now: Arc<Mutex<Now>>,
    _buttons: Option<Receiver>,
    /// The player's view, which keeps the screen on.
    view: Mutex<Option<GlobalRef>>,
}

impl MediaControls {
    /// Hears the session's and the notification's buttons, which act on
    /// [mpv] or reach the page through [emit].
    pub(crate) fn new(env: &mut JNIEnv<'_>, mpv: Arc<Mpv>, emit: Emit) -> MediaControls {
        let held = Mutex::new(SoundHeld::default());
        let buttons = receiver::register(env, BUTTON, move |env, intent| {
            let button = string_extra(env, intent, "button")?;
            if let Some(notice) = button.as_deref().and_then(sound_notice) {
                crate::sound_notice::hear(&mpv, &held, notice);
                return Ok(());
            }
            match button.as_deref() {
                Some("play") => {
                    mpv.set_property("pause", "no");
                }
                Some("pause" | "stop") => {
                    mpv.set_property("pause", "yes");
                }
                Some(button @ ("next" | "previous")) => emit("button", json!({"button": button})),
                Some(_) => {}
                None => {
                    let key = env.new_string("seek")?;
                    let seek = env
                        .call_method(
                            intent,
                            "getLongExtra",
                            "(Ljava/lang/String;J)J",
                            &[JValue::Object(&key), JValue::Long(-1)],
                        )?
                        .j()?;
                    if seek >= 0 {
                        let at = format!("{:.3}", seek as f64 / 1000.0);
                        mpv.command(&["seek", &at, "absolute"]);
                    }
                }
            }
            Ok(())
        });
        if let Err(err) = &buttons {
            crate::app_warn!("media controls: the buttons cannot be heard: {err}");
        }
        MediaControls {
            now: Arc::new(Mutex::new(Now {
                status: "paused",
                rate: 1.0,
                ..Now::default()
            })),
            _buttons: buttons.ok(),
            view: Mutex::new(None),
        }
    }

    /// The player's view, which keeps the screen on.
    pub(crate) fn set_view(&self, view: GlobalRef) {
        *self.view.lock().expect("lock poisoned by a panic") = Some(view);
    }

    fn change(&self, f: impl FnOnce(&mut Now)) {
        let now = {
            let mut now = self.now.lock().expect("lock poisoned by a panic");
            let before = now.clone();
            f(&mut now);
            if *now == before {
                return;
            }
            now.clone()
        };
        update(&now);
    }
}

/// What `SoundFocus` tells with [button], if it is not a button.
fn sound_notice(button: &str) -> Option<SoundNotice> {
    Some(match button {
        "taken" => SoundNotice::Taken,
        "interrupted" => SoundNotice::Interrupted,
        "over" => SoundNotice::Over { resume: true },
        "unplugged" => SoundNotice::Unplugged,
        _ => return None,
    })
}

/// Hands [now] to the service. Any thread.
fn update(now: &Now) {
    let done = nsh_android::with_env(|env| {
        let Some(context) = app_context() else {
            return Ok(());
        };
        let service = class(env, SERVICE)?;
        let title = env.new_string(&now.shown.title)?;
        let artist = env.new_string(&now.shown.channel)?;
        let status = env.new_string(now.status)?;
        env.call_static_method(
            &service,
            "update",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZJJF)V",
            &[
                JValue::Object(&context),
                JValue::Object(&title),
                JValue::Object(&artist),
                JValue::Object(&status),
                JValue::Bool(now.shown.next.into()),
                JValue::Bool(now.shown.previous.into()),
                JValue::Long(now.position),
                JValue::Long(now.duration),
                JValue::Float(now.rate as f32),
            ],
        )?;
        Ok(())
    });
    if let Err(err) = done {
        crate::app_debug!("media controls: {err}");
    }
}

/// Gives the service the picture [bytes] (none: no picture).
fn artwork(bytes: Option<&[u8]>) {
    let done = nsh_android::with_env(|env| {
        let Some(context) = app_context() else {
            return Ok(());
        };
        let service = class(env, SERVICE)?;
        let array = match bytes {
            Some(bytes) => JObject::from(env.byte_array_from_slice(bytes)?),
            None => JObject::null(),
        };
        env.call_static_method(
            &service,
            "artwork",
            "(Landroid/content/Context;[B)V",
            &[JValue::Object(&context), JValue::Object(&array)],
        )?;
        Ok(())
    });
    if let Err(err) = done {
        crate::app_debug!("media controls: {err}");
    }
}

/// The thumbnail at [address], fetched with the core's HTTPS (its own
/// certificate checks, which Android's would not follow), handed over if
/// [now] still shows it.
fn fetch_artwork(address: String, now: Arc<Mutex<Now>>) {
    lumtub_net::http::runtime().spawn(async move {
        let Ok(response) = lumtub_net::http::client().get(&address).send().await else {
            return;
        };
        if !response.status().is_success() {
            return;
        }
        let Some(bytes) = lumtub_net::http::read_capped(response).await else {
            return;
        };
        let wanted = now
            .lock()
            .expect("lock poisoned by a panic")
            .shown
            .thumbnail
            == address;
        if wanted && bytes.len() <= MAX_ARTWORK {
            artwork(Some(&bytes));
        }
    });
}

/// The string extra [name] of [intent], if it has one.
pub(crate) fn string_extra(
    env: &mut JNIEnv<'_>,
    intent: &JObject<'_>,
    name: &str,
) -> nsh_android::jni::errors::Result<Option<String>> {
    let key = env.new_string(name)?;
    let value = env
        .call_method(
            intent,
            "getStringExtra",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&key)],
        )?
        .l()?;
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(env.get_string(&JString::from(value))?.into()))
}

impl Controls for MediaControls {
    fn show(&self, shown: &Shown) {
        let picture = {
            let now = self.now.lock().expect("lock poisoned by a panic");
            now.shown.thumbnail != shown.thumbnail
        };
        self.change(|now| now.shown = shown.clone());
        if picture {
            artwork(None);
            if shown.thumbnail.starts_with("https://") {
                fetch_artwork(shown.thumbnail.clone(), Arc::clone(&self.now));
            }
        }
    }

    /// The player's state (REQUIREMENTS.md section 2) as the notification's:
    /// a video loading or waiting for data is going to play.
    fn state(&self, state: &str) {
        let status = match state {
            "playing" | "buffering" | "seeking" | "loading" => "playing",
            _ => "paused",
        };
        if status == "playing" && !ASKED.swap(true, Ordering::Relaxed) {
            let asked = nsh_android::permissions::request(&[NOTIFICATIONS]);
            lumtub_net::http::runtime().spawn(async move {
                if let Err(err) = asked.await {
                    crate::app_debug!("media controls: notifications not asked: {err}");
                }
            });
        }
        self.change(|now| now.status = status);
    }

    fn awake(&self, on: bool) {
        let view = self.view.lock().expect("lock poisoned by a panic");
        let Some(view) = view.as_ref() else { return };
        let done = nsh_android::with_env(|env| {
            let pip = class(env, "io.github.lumtub.nsh.Pip")?;
            env.call_static_method(
                &pip,
                "keepScreenOn",
                "(Landroid/view/View;Z)V",
                &[JValue::Object(view.as_obj()), JValue::Bool(on.into())],
            )?;
            Ok::<_, nsh_android::jni::errors::Error>(())
        });
        if let Err(err) = done {
            crate::app_debug!("player: the screen may turn off: {err}");
        }
    }

    fn timeline(&self, position: f64, duration: f64, rate: f64) {
        let ms = |seconds: f64| (seconds.max(0.0) * 1000.0) as i64;
        self.change(|now| {
            now.position = ms(position);
            now.duration = ms(duration);
            now.rate = rate;
        });
    }
}

impl Drop for MediaControls {
    fn drop(&mut self) {
        let mut now = self.now.lock().expect("lock poisoned by a panic").clone();
        now.status = "stopped";
        update(&now);
    }
}

/// Hears picture in picture start and end, as the player's `pip` event
/// (`{on}`).
pub(crate) fn pip_receiver(env: &mut JNIEnv<'_>, emit: Emit) -> Option<Receiver> {
    let made = receiver::register(env, PIP, move |env, intent| {
        let key = env.new_string("on")?;
        let on = env
            .call_method(
                intent,
                "getBooleanExtra",
                "(Ljava/lang/String;Z)Z",
                &[JValue::Object(&key), JValue::Bool(false.into())],
            )?
            .z()?;
        emit("pip", json!({"on": on}));
        Ok(())
    });
    made.inspect_err(|err| crate::app_warn!("picture in picture cannot be heard: {err}"))
        .ok()
}

/// Lets Android enter picture in picture on going home ([auto]), with the
/// picture's width over its height [aspect] (0: unknown), from the
/// activity [view] is in. UI thread.
pub(crate) fn set_pip(env: &mut JNIEnv<'_>, view: &JObject<'_>, auto: bool, aspect: f64) {
    if !is_view(env, view) {
        return;
    }
    let done = (|| {
        let pip = class(env, "io.github.lumtub.nsh.Pip")?;
        env.call_static_method(
            &pip,
            "set",
            "(Landroid/view/View;ZD)V",
            &[
                JValue::Object(view),
                JValue::Bool(auto.into()),
                JValue::Double(aspect),
            ],
        )?;
        Ok::<_, nsh_android::jni::errors::Error>(())
    })();
    clear(env, done);
}

/// Enters picture in picture now. UI thread.
pub(crate) fn enter_pip(env: &mut JNIEnv<'_>, view: &JObject<'_>, aspect: f64) -> bool {
    if !is_view(env, view) {
        return false;
    }
    let done = (|| {
        let pip = class(env, "io.github.lumtub.nsh.Pip")?;
        env.call_static_method(
            &pip,
            "enter",
            "(Landroid/view/View;D)Z",
            &[JValue::Object(view), JValue::Double(aspect)],
        )?
        .z()
    })();
    clear(env, done).unwrap_or(false)
}

/// Fits the screen to a video of [fps] frames a second (0: its own mode
/// again), from the activity [view] is in (`fitFrameRate`). UI thread.
pub(crate) fn fit_frame_rate(env: &mut JNIEnv<'_>, view: &JObject<'_>, fps: f64) {
    if !is_view(env, view) {
        return;
    }
    let done = (|| {
        let rate = class(env, "io.github.lumtub.nsh.FrameRate")?;
        env.call_static_method(
            &rate,
            "fit",
            "(Landroid/view/View;D)V",
            &[JValue::Object(view), JValue::Double(fps)],
        )?;
        Ok::<_, nsh_android::jni::errors::Error>(())
    })();
    clear(env, done);
}

/// Whether [object] is a view: the player's stands in with the Context
/// when no surface could be made.
fn is_view(env: &mut JNIEnv<'_>, object: &JObject<'_>) -> bool {
    env.is_instance_of(object, "android/view/View")
        .unwrap_or(false)
}

/// [done], with a Java exception it left described to the log and cleared.
fn clear<T>(env: &mut JNIEnv<'_>, done: nsh_android::jni::errors::Result<T>) -> Option<T> {
    match done {
        Ok(value) => Some(value),
        Err(err) => {
            if env.exception_check().unwrap_or(false) {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            crate::app_warn!("picture in picture: {err}");
            None
        }
    }
}

/// A command's `aspect`, the picture's width over its height: finite and
/// positive, else 0 (unknown).
pub(crate) fn aspect_of(args: &JsonValue) -> f64 {
    args.get("aspect")
        .and_then(JsonValue::as_f64)
        .filter(|a| a.is_finite() && *a > 0.0)
        .unwrap_or(0.0)
}
