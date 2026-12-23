//! The player's picture on Android: an `android.view.SurfaceView` (in the
//! app's `PictureBox`) that libmpv draws into with its own video output (`gpu-context=android`),
//! as the Flutter app's media_kit does (vendor/media_kit_video,
//! `AndroidVideoController`): `wid` is a JNI global reference to the
//! view's `Surface`, given with `android-surface-size` before the video
//! output starts again, and taken back (`vo=null`, `wid=0`) before the
//! surface is destroyed. Where nothing needs libmpv's renderer MediaCodec
//! decodes straight into it instead (`android_output.rs`). The view sits under the window like any
//! SurfaceView, so the controls TSX draws after it lie over the picture.
//!
//! The surface's callbacks (`SurfaceHolder.Callback`) are a proxy of NSH's
//! (`nsh::proxy`), on the UI thread. The media notification, its session
//! and picture in picture are `android_media.rs`'s.
//!
//! Android's own events: `direct` (`{on}`) when the picture goes straight
//! to the screen, where only the page can draw subtitles, `pip` (`{on}`) when the system's picture in
//! picture starts or ends. Commands: `pip` (`{auto, aspect}`: whether
//! going home enters picture in picture, and the picture's width over its
//! height), `enterPip` (`{aspect}`).
//!
//! Release order: the surface is taken from libmpv, then the media
//! controls and the broadcasts heard go (they hold libmpv), then libmpv
//! stops (see `player.rs`), then the callbacks go.

use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use nsh_android::jni::objects::{GlobalRef, JObjectArray, JValue};
use nsh_android::jni::{self, JNIEnv};
use nsh_android::proxy::{self, Proxy};
use nsh_android::receiver::Receiver;
use nsh_android::{ComponentContext, Components, NativeComponent};
use nsh_core::JsonValue;
use serde_json::json;

use crate::android_java::class;
use crate::android_media::{self, MediaControls};
use crate::android_output::Output;
use crate::mpv::Mpv;
use crate::player::{self, Controls, Emit, Running, Shown};

/// The decoders media_kit lists for MediaCodec on Android.
const HWDEC_CODECS: &str = "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1";
/// The app's Java view that holds the picture's surface.
const PICTURE_BOX: &str = "io.github.lumtub.nsh.PictureBox";
/// `SurfaceHolder.Callback`.
const CALLBACK: &str = "android.view.SurfaceHolder$Callback";

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    // The subtitle fonts' folder is made ahead, so that the first player
    // does not do that file work on the UI thread.
    lumtub_net::http::runtime().spawn_blocking(crate::system_fonts::subtitle_folder);
    // So the first video's formats know the screen and the decoders.
    crate::screen_hdr::prime();
    crate::formats::adapter();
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
    let mut options = vec![
        ("vo", "null".to_owned()),
        ("vid", "auto".to_owned()),
        ("opengl-es", "yes".to_owned()),
        ("force-window", "yes".to_owned()),
        ("gpu-context", "android".to_owned()),
        ("sub-use-margins", "no".to_owned()),
        ("sub-font-provider", "none".to_owned()),
        ("sub-scale-with-window", "yes".to_owned()),
        ("hwdec-codecs", HWDEC_CODECS.to_owned()),
    ];
    // libass has no font provider here: without these it draws nothing.
    if let Some(fonts) = crate::system_fonts::subtitle_folder() {
        options.push(("sub-fonts-dir", fonts.to_string_lossy().into_owned()));
    }
    options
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

/// The view the picture shows in, and the surface's in it.
fn picture_box(
    env: &mut JNIEnv<'_>,
    context: &ComponentContext,
) -> jni::errors::Result<(GlobalRef, GlobalRef)> {
    let class = class(env, PICTURE_BOX)?;
    let view = env.new_object(
        &class,
        "(Landroid/content/Context;)V",
        &[JValue::Object(context.android_context().as_obj())],
    )?;
    let surface = env
        .call_method(&view, "surface", "()Landroid/view/SurfaceView;", &[])?
        .l()?;
    Ok((env.new_global_ref(view)?, env.new_global_ref(surface)?))
}

/// Gives the surface in [view] the picture's shape, from any thread.
fn shaper(view: GlobalRef) -> Box<dyn Fn(f64, bool) + Send> {
    Box::new(move |aspect, covers| {
        let shaped = nsh_android::with_env(|env| {
            let arguments = [JValue::Double(aspect), JValue::Bool(covers.into())];
            env.call_method(view.as_obj(), "shape", "(DZ)V", &arguments)
                .map(|_| ())
        });
        if let Err(err) = shaped {
            crate::app_warn!("player: the picture keeps its box's shape: {err}");
        }
    })
}

/// Calls [method] of [surface]'s holder with [callback].
fn hear(
    env: &mut JNIEnv<'_>,
    surface: &GlobalRef,
    method: &str,
    callback: &Proxy,
) -> jni::errors::Result<()> {
    let holder = env
        .call_method(
            surface.as_obj(),
            "getHolder",
            "()Landroid/view/SurfaceHolder;",
            &[],
        )?
        .l()?;
    env.call_method(
        &holder,
        method,
        "(Landroid/view/SurfaceHolder$Callback;)V",
        &[JValue::Object(callback.as_obj())],
    )
    .map(|_| ())
}

struct Player {
    emit: Emit,
    running: Option<Running>,
    /// The app's `PictureBox`, and the surface's view in it.
    view: GlobalRef,
    surface: Option<GlobalRef>,
    output: Arc<Mutex<Output>>,
    callback: Option<Proxy>,
    shown: Shown,
    controls: Option<Arc<MediaControls>>,
    pip: Option<Receiver>,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let emit: Emit = {
            let context = context.clone();
            Arc::new(move |name: &str, data: JsonValue| context.emit(name, data))
        };
        let (view, surface) = match context.with_env(|env| picture_box(env, &context)) {
            Ok((view, surface)) => (view, Some(surface)),
            Err(err) => {
                crate::app_warn!("player: no view for the picture: {err}");
                (context.android_context().clone(), None)
            }
        };
        let output = Arc::new(Mutex::new(Output::new(
            shaper(view.clone()),
            Arc::clone(&emit),
        )));
        let told = {
            let output = Arc::clone(&output);
            Box::new(move |mpv: &Mpv, moment| {
                let mut output = output.lock().expect("lock poisoned by a panic");
                output.told(mpv, moment);
            })
        };
        let running = player::start(&video_options(), Arc::clone(&emit), told);
        let mpv = running.as_ref().map(|running| Arc::clone(&running.mpv));
        if let Some(mpv) = &mpv {
            watch_memory(&context, mpv);
        }
        let heard = context.with_env(|env| {
            let Some((mpv, surface)) = mpv.zip(surface.as_ref()) else {
                return Ok(None);
            };
            let surfaces = Arc::clone(&output);
            let callback = proxy::implement(env, &[CALLBACK], move |env, method, args| {
                let mut output = surfaces.lock().expect("lock poisoned by a panic");
                match method {
                    // The first change follows creation with the size.
                    "surfaceChanged" => {
                        let size = (
                            int_arg(env, args, 2).unwrap_or(1),
                            int_arg(env, args, 3).unwrap_or(1),
                        );
                        if !output.has_surface() {
                            if let Some(surface) = surface_of(env, args) {
                                crate::app_info!("player: video output made");
                                crate::engine_options::background(&mpv, false);
                                output.attach(&mpv, surface, size);
                            }
                        } else {
                            output.resize(&mpv, size);
                        }
                    }
                    "surfaceDestroyed" => {
                        crate::app_info!("player: video output released");
                        output.detach(&mpv);
                        // The app is away (or the player closing).
                        crate::engine_options::background(&mpv, true);
                    }
                    _ => {}
                }
                Ok(None)
            })?;
            hear(env, surface, "addCallback", &callback)?;
            Ok(Some(callback))
        });
        let callback = heard.unwrap_or_else(|err| {
            crate::app_warn!("player: no surface for the picture: {err}");
            None
        });
        let heard = context.with_env(|env| {
            let controls = running.as_ref().map(|running| {
                let controls = Arc::new(MediaControls::new(
                    env,
                    Arc::clone(&running.mpv),
                    Arc::clone(&emit),
                ));
                match env.new_global_ref(view.as_obj()) {
                    Ok(view) => controls.set_view(view),
                    Err(err) => crate::app_warn!("player: the screen may turn off: {err}"),
                }
                *running.media.lock().expect("lock poisoned by a panic") =
                    Some(Arc::clone(&controls) as Arc<dyn Controls>);
                controls
            });
            Ok((
                controls,
                android_media::pip_receiver(env, Arc::clone(&emit)),
            ))
        });
        let (controls, pip) = heard.unwrap_or_else(|err| {
            crate::app_warn!("player: no media controls: {err}");
            (None, None)
        });
        Player {
            emit,
            running,
            view,
            surface,
            output,
            callback,
            shown: Shown::default(),
            controls,
            pip,
        }
    }
}

/// The player now open, for the system's memory warnings.
static OPEN: Mutex<Weak<Mpv>> = Mutex::new(Weak::new());

/// `ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW` and
/// `TRIM_MEMORY_UI_HIDDEN`, which only says the app is out of sight.
const TRIM_RUNNING_LOW: i32 = 10;
const TRIM_UI_HIDDEN: i32 = 20;

/// Gives [mpv] the smaller cache when Android says memory is short
/// (`onTrimMemory`); the callbacks are registered once, for good.
fn watch_memory(context: &ComponentContext, mpv: &Arc<Mpv>) {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    *OPEN.lock().expect("lock poisoned by a panic") = Arc::downgrade(mpv);
    REGISTERED.get_or_init(|| {
        context
            .with_env(|env| {
                let callbacks = proxy::implement(
                    env,
                    &["android.content.ComponentCallbacks2"],
                    move |env, method, args| {
                        let short = match method {
                            "onLowMemory" => true,
                            "onTrimMemory" => int_arg(env, args, 0).is_some_and(|level| {
                                level >= TRIM_RUNNING_LOW && level != TRIM_UI_HIDDEN
                            }),
                            _ => false,
                        };
                        let open = OPEN.lock().expect("lock poisoned by a panic").upgrade();
                        if short && let Some(mpv) = open {
                            crate::app_info!("player: the system is short of memory");
                            crate::engine_options::background(&mpv, true);
                        }
                        Ok(None)
                    },
                )?;
                env.call_method(
                    context.android_context().as_obj(),
                    "registerComponentCallbacks",
                    "(Landroid/content/ComponentCallbacks;)V",
                    &[JValue::Object(callbacks.as_obj())],
                )?;
                Ok(())
            })
            .inspect_err(|err| crate::app_warn!("player: no memory warnings: {err}"))
            .is_ok()
    });
}

impl NativeComponent for Player {
    fn view(&self) -> &GlobalRef {
        &self.view
    }

    fn set_prop(&mut self, _env: &mut JNIEnv<'_>, name: &str, value: Option<&JsonValue>) {
        if self.shown.set(name, value) {
            if let Some(controls) = &self.controls {
                controls.show(&self.shown);
            }
            return;
        }
        if name != "source" {
            return;
        }
        let source = value
            .and_then(JsonValue::as_f64)
            .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
            .map(|n| n as u64);
        match &self.running {
            Some(running) => {
                self.output
                    .lock()
                    .expect("lock poisoned by a panic")
                    .opened(&running.mpv);
                running.play(source);
            }
            None => player::missing(&self.emit),
        }
    }

    fn command(&mut self, env: &mut JNIEnv<'_>, name: &str, args: &JsonValue) {
        match name {
            "pip" => {
                let auto = args.get("auto").and_then(JsonValue::as_bool) == Some(true);
                android_media::set_pip(
                    env,
                    self.view.as_obj(),
                    auto,
                    android_media::aspect_of(args),
                );
            }
            "frameRate" => {
                let fps = args.get("fps").and_then(JsonValue::as_f64).unwrap_or(0.0);
                android_media::fit_frame_rate(env, self.view.as_obj(), fps);
            }
            "enterPip" => {
                if !android_media::enter_pip(
                    env,
                    self.view.as_obj(),
                    android_media::aspect_of(args),
                ) {
                    crate::app_info!("player: picture in picture was refused");
                    (self.emit)(
                        "notice",
                        json!({"text": "Could not open picture in picture"}),
                    );
                }
            }
            _ => {
                if let Some(running) = &self.running {
                    let mut output = self.output.lock().expect("lock poisoned by a panic");
                    output.note(name, args);
                    let waits = name == "screenshot" && output.shoot(args);
                    drop(output);
                    if !waits {
                        running.command(name, args);
                    }
                    running.mpv.wakeup();
                }
            }
        }
    }

    fn destroy(&mut self, env: &mut JNIEnv<'_>) {
        // Going home with no video plays on without picture in picture.
        android_media::set_pip(env, self.view.as_obj(), false, 0.0);
        android_media::fit_frame_rate(env, self.view.as_obj(), 0.0);
        if let Some((callback, surface)) = self.callback.as_ref().zip(self.surface.as_ref()) {
            let removed = hear(env, surface, "removeCallback", callback);
            if removed.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
        }
        self.release();
    }
}

impl Player {
    /// Takes the surface from libmpv, drops the media controls and the
    /// callbacks (which hold libmpv), then stops libmpv.
    fn release(&mut self) {
        self.pip = None;
        let Some(running) = self.running.take() else {
            return;
        };
        self.output
            .lock()
            .expect("lock poisoned by a panic")
            .detach(&running.mpv);
        self.controls = None;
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
