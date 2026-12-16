//! The player's picture on Android: an `android.view.SurfaceView` that
//! libmpv draws into with its own video output (`gpu-context=android`),
//! as the Flutter app's media_kit does (vendor/media_kit_video,
//! `AndroidVideoController`): `wid` is a JNI global reference to the
//! view's `Surface`, given with `android-surface-size` before the video
//! output starts again, and taken back (`vo=null`, `wid=0`) before the
//! surface is destroyed. The view sits under the window like any
//! SurfaceView, so the controls TSX draws after it lie over the picture.
//!
//! The surface's callbacks (`SurfaceHolder.Callback`) are a proxy of NSH's
//! (`nsh::proxy`), on the UI thread. There are no system media controls
//! (MediaSession) yet.
//!
//! Release order: the surface is taken from libmpv, then libmpv stops (see
//! `player.rs`), then the callbacks go.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use nsh_android::jni::JNIEnv;
use nsh_android::jni::objects::{GlobalRef, JObjectArray, JValue};
use nsh_android::proxy::{self, Proxy};
use nsh_android::{ComponentContext, Components, NativeComponent};
use nsh_core::JsonValue;

use crate::mpv::Mpv;
use crate::player::{self, Emit, Running, Shown};

/// The decoders media_kit lists for MediaCodec on Android.
const HWDEC_CODECS: &str = "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1";
/// The video outputs, in the order tried (`androidVideoOutput`).
const VIDEO_OUTPUT: &str = "gpu-next,gpu";
/// `SurfaceHolder.Callback`.
const CALLBACK: &str = "android.view.SurfaceHolder$Callback";

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

/// The options media_kit sets on Android before a surface is there
/// (`AndroidVideoController.create`): no video output until `wid` is set.
fn video_options() -> Vec<(&'static str, String)> {
    vec![
        ("vo", "null".to_owned()),
        ("vid", "auto".to_owned()),
        ("opengl-es", "yes".to_owned()),
        ("force-window", "yes".to_owned()),
        ("gpu-context", "android".to_owned()),
        ("sub-use-margins", "no".to_owned()),
        ("sub-font-provider", "none".to_owned()),
        ("sub-scale-with-window", "yes".to_owned()),
        ("hwdec-codecs", HWDEC_CODECS.to_owned()),
    ]
}

/// The surface libmpv draws into, while there is one.
#[derive(Default)]
struct Output {
    surface: Option<GlobalRef>,
    size: (i32, i32),
}

impl Output {
    /// Hands libmpv [surface] of [size] pixels, as `widListener` does:
    /// the output off, then the size, the surface and the output again,
    /// then a seek to where it is so a paused picture shows.
    fn attach(&mut self, mpv: &Mpv, surface: GlobalRef, size: (i32, i32)) {
        let size = (size.0.max(1), size.1.max(1));
        mpv.set_property("vo", "null");
        mpv.set_property("android-surface-size", &format!("{}x{}", size.0, size.1));
        mpv.set_property("wid", &(surface.as_obj().as_raw() as i64).to_string());
        mpv.set_property("vo", VIDEO_OUTPUT);
        if let Some(at) = mpv.double("time-pos") {
            mpv.command(&["seek", &format!("{at:.3}"), "absolute"]);
        }
        self.surface = Some(surface);
        self.size = size;
    }

    /// Takes the surface back from libmpv, before it is destroyed.
    fn detach(&mut self, mpv: &Mpv) {
        if self.surface.take().is_some() {
            mpv.set_property("vo", "null");
            mpv.set_property("wid", "0");
        }
    }

    /// The surface is [size] pixels now.
    fn resize(&mut self, mpv: &Mpv, size: (i32, i32)) {
        let size = (size.0.max(1), size.1.max(1));
        if self.surface.is_some() && size != self.size {
            self.size = size;
            mpv.set_property("android-surface-size", &format!("{}x{}", size.0, size.1));
        }
    }
}

/// The `int` argument [index] of a callback's [args].
fn int_arg(env: &mut JNIEnv<'_>, args: &JObjectArray<'_>, index: i32) -> Option<i32> {
    let value = env.get_object_array_element(args, index).ok()?;
    env.call_method(&value, "intValue", "()I", &[])
        .ok()?
        .i()
        .ok()
}

/// The `Surface` of the holder that is argument 0 of [args].
fn surface_of(env: &mut JNIEnv<'_>, args: &JObjectArray<'_>) -> Option<GlobalRef> {
    let holder = env.get_object_array_element(args, 0).ok()?;
    let surface = env
        .call_method(&holder, "getSurface", "()Landroid/view/Surface;", &[])
        .ok()?
        .l()
        .ok()?;
    if surface.is_null() {
        return None;
    }
    env.new_global_ref(surface).ok()
}

struct Player {
    emit: Emit,
    running: Option<Running>,
    view: GlobalRef,
    output: Arc<Mutex<Output>>,
    callback: Option<Proxy>,
    shown: Shown,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let emit: Emit = {
            let context = context.clone();
            Arc::new(move |name: &str, data: JsonValue| context.emit(name, data))
        };
        let running = player::start(&video_options(), Arc::clone(&emit), Box::new(|_: &Mpv| {}));
        let output = Arc::new(Mutex::new(Output::default()));
        let mpv = running.as_ref().map(|running| Arc::clone(&running.mpv));
        let made = context.with_env(|env| {
            let view = env.new_object(
                "android/view/SurfaceView",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context.android_context().as_obj())],
            )?;
            let view = env.new_global_ref(view)?;
            let Some(mpv) = mpv else {
                return Ok((view, None));
            };
            let surfaces = Arc::clone(&output);
            let callback = proxy::implement(env, &[CALLBACK], move |env, method, args| {
                let mut output = surfaces.lock().unwrap_or_else(|e| e.into_inner());
                match method {
                    // The first change follows creation with the size.
                    "surfaceChanged" => {
                        let size = (
                            int_arg(env, args, 2).unwrap_or(1),
                            int_arg(env, args, 3).unwrap_or(1),
                        );
                        if output.surface.is_none() {
                            if let Some(surface) = surface_of(env, args) {
                                output.attach(&mpv, surface, size);
                            }
                        } else {
                            output.resize(&mpv, size);
                        }
                    }
                    "surfaceDestroyed" => output.detach(&mpv),
                    _ => {}
                }
                Ok(None)
            })?;
            let holder = env
                .call_method(&view, "getHolder", "()Landroid/view/SurfaceHolder;", &[])?
                .l()?;
            env.call_method(
                &holder,
                "addCallback",
                "(Landroid/view/SurfaceHolder$Callback;)V",
                &[JValue::Object(callback.as_obj())],
            )?;
            Ok((view, Some(callback)))
        });
        let (view, callback) = made.unwrap_or_else(|err| {
            log::warn!("player: no surface for the picture: {err}");
            (context.android_context().clone(), None)
        });
        Player {
            emit,
            running,
            view,
            output,
            callback,
            shown: Shown::default(),
        }
    }
}

impl NativeComponent for Player {
    fn view(&self) -> &GlobalRef {
        &self.view
    }

    fn set_prop(&mut self, _env: &mut JNIEnv<'_>, name: &str, value: Option<&JsonValue>) {
        if self.shown.set(name, value) || name != "source" {
            return;
        }
        let source = value
            .and_then(JsonValue::as_f64)
            .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
            .map(|n| n as u64);
        match &self.running {
            Some(running) => running.play(source),
            None => player::missing(&self.emit),
        }
    }

    fn command(&mut self, _env: &mut JNIEnv<'_>, name: &str, args: &JsonValue) {
        if let Some(running) = &self.running {
            running.command(name, args);
        }
    }

    fn destroy(&mut self, env: &mut JNIEnv<'_>) {
        if let Some(callback) = &self.callback {
            let removed = env
                .call_method(
                    self.view.as_obj(),
                    "getHolder",
                    "()Landroid/view/SurfaceHolder;",
                    &[],
                )
                .and_then(|holder| holder.l())
                .and_then(|holder| {
                    env.call_method(
                        &holder,
                        "removeCallback",
                        "(Landroid/view/SurfaceHolder$Callback;)V",
                        &[JValue::Object(callback.as_obj())],
                    )
                });
            if removed.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
        }
        self.release();
    }
}

impl Player {
    /// Takes the surface from libmpv, drops the callbacks (which hold
    /// libmpv), then stops libmpv.
    fn release(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        self.output
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .detach(&running.mpv);
        self.callback = None;
        running.stop();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // `destroy` runs first when NSH removes the element.
        self.release();
    }
}
