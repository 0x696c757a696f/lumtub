//! What the phone's own system does for the app on Android, as the Flutter
//! app's MainActivity and WebSignInActivity.kt do: Google's sign-in to
//! YouTube in a page of Lumtub's own, whose cookies are the file it hands
//! back (`io.github.lumtub.nsh.WebSignInActivity`,
//! nsh-shell/android/java), and the screen's rotation locked to the way the
//! phone is held (`SystemChrome.setPreferredOrientations`).

use nsh_android::activity::{self, RESULT_OK};
use nsh_android::jni::JNIEnv;
use nsh_android::jni::errors::Error;
use nsh_android::jni::objects::{JObject, JString, JValue};
use nsh_core::element::run_on_main_thread;

use crate::android_java::{app_context, class};
use crate::android_media::string_extra;

const SIGN_IN: &str = "io.github.lumtub.nsh.WebSignInActivity";
const INSTALLER: &str = "io.github.lumtub.nsh.ApkInstaller";
const BOT_GUARD: &str = "io.github.lumtub.nsh.BotGuardPage";
const DOWNLOADS: &str = "io.github.lumtub.nsh.SharedDownloads";
const SIGN_IN_WAIT: &str = "io.github.lumtub.nsh.SignInService";
const OPEN: &str = "io.github.lumtub.nsh.OpenActivity";
const DOWNLOAD_SERVICE: &str = "io.github.lumtub.nsh.DownloadService";
const FRAME_RATE: &str = "io.github.lumtub.nsh.FrameRate";
const HOME_ICON: &str = "io.github.lumtub.nsh.HomeIcon";
const DEVICE_SEARCH: &str = "io.github.lumtub.nsh.DeviceSearch";
const SAVE_DOCUMENT: &str = "io.github.lumtub.nsh.SaveDocument";

/// `ActivityInfo.SCREEN_ORIENTATION_*`: unspecified (rotate with the
/// phone), landscape and portrait, each either way up.
const UNSPECIFIED: i32 = -1;
const SENSOR_LANDSCAPE: i32 = 6;
const SENSOR_PORTRAIT: i32 = 7;

/// Opens Google's sign-in page over the app; the path of the file the
/// youtube.com cookies are in once YouTube shows the account signed in,
/// none when the page was closed before.
pub(crate) async fn web_sign_in() -> Option<String> {
    let started = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let page = class(env, SIGN_IN)?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Landroid/content/Context;Ljava/lang/Class;)V",
            &[JValue::Object(&context), JValue::Object(&page)],
        )?;
        Ok(activity::start_for_result(env, &intent))
    })
    .map_err(|err| crate::app_warn!("The in-app sign-in did not start: {err}"))
    .ok()?;
    let answer = started.await.ok()?;
    if answer.code != RESULT_OK {
        return None;
    }
    let data = answer.data?;
    nsh_android::with_env(|env| string_extra(env, data.as_obj(), "path"))
        .ok()
        .flatten()
}

/// Asks where to keep a copy of the file at [from], offered as [name] of
/// type [mime] (`saveFile`), and writes it there; false when the picker was
/// closed without a place.
pub(crate) async fn save_document(
    from: String,
    name: String,
    mime: &'static str,
) -> Result<bool, String> {
    let started = nsh_android::with_env(|env| {
        let action = env.new_string("android.intent.action.CREATE_DOCUMENT")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let openable = env.new_string("android.intent.category.OPENABLE")?;
        env.call_method(
            &intent,
            "addCategory",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&openable)],
        )?;
        let mime = env.new_string(mime)?;
        env.call_method(
            &intent,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&mime)],
        )?;
        let key = env.new_string("android.intent.extra.TITLE")?;
        let name = env.new_string(name)?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&key), JValue::Object(&name)],
        )?;
        Ok(activity::start_for_result(env, &intent))
    })
    .map_err(|e| e.to_string())?;
    let answer = started.await.map_err(|e| e.to_string())?;
    let Some(data) = answer.data.filter(|_| answer.code == RESULT_OK) else {
        return Ok(false);
    };
    let written = tokio::task::spawn_blocking(move || {
        nsh_android::with_env(|env| {
            let context = app_context().ok_or(Error::NullPtr("context"))?;
            let uri = env
                .call_method(data.as_obj(), "getData", "()Landroid/net/Uri;", &[])?
                .l()?;
            let from = env.new_string(from)?;
            let class = class(env, SAVE_DOCUMENT)?;
            env.call_static_method(
                &class,
                "write",
                "(Landroid/content/Context;Landroid/net/Uri;Ljava/lang/String;)Z",
                &[
                    JValue::Object(&context),
                    JValue::Object(&uri),
                    JValue::Object(&from),
                ],
            )?
            .z()
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    if !written {
        return Err("The file could not be written.".to_owned());
    }
    Ok(true)
}

/// Keeps the app awake while Google's sign-in goes on in the browser, which
/// returns to a server in the app (`holdForSignIn`), until it is dropped.
pub(crate) struct SignInHold;

impl SignInHold {
    pub(crate) fn new() -> SignInHold {
        sign_in_wait("start");
        SignInHold
    }
}

impl Drop for SignInHold {
    fn drop(&mut self) {
        sign_in_wait("stop");
    }
}

/// Keeps the app awake while `count` downloads run, the one that runs alone
/// being [title], [percent] of them done (-1: unknown); 0: none is left.
pub(crate) fn downloading(count: i32, title: &str, percent: i32) {
    let told = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let service = class(env, DOWNLOAD_SERVICE)?;
        let title = env.new_string(title)?;
        env.call_static_method(
            &service,
            "update",
            "(Landroid/content/Context;ILjava/lang/String;I)V",
            &[
                JValue::Object(&context),
                JValue::Int(count),
                JValue::Object(&title),
                JValue::Int(percent),
            ],
        )
        .map(|_| ())
    });
    if let Err(err) = told {
        crate::app_warn!("The download service was not told: {err}");
    }
}

/// Shows the launcher entry `entry` of nsh.json on the home screen and no
/// other (HomeIcon.java).
pub(crate) fn home_icon(entry: &str) {
    let told = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let icon = class(env, HOME_ICON)?;
        let entry = env.new_string(entry)?;
        env.call_static_method(
            &icon,
            "show",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(&context), JValue::Object(&entry)],
        )
        .map(|_| ())
    });
    if let Err(err) = told {
        crate::app_warn!("The home screen icon was not changed: {err}");
    }
}

fn sign_in_wait(method: &str) {
    let told = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let service = class(env, SIGN_IN_WAIT)?;
        env.call_static_method(
            &service,
            method,
            "(Landroid/content/Context;)V",
            &[JValue::Object(&context)],
        )
        .map(|_| ())
    });
    if let Err(err) = told {
        crate::app_warn!("The sign-in service did not {method}: {err}");
    }
}

/// Whether the app may record from the microphone, asking the user the first
/// time (`MainActivity.askMicrophone`); false when it was refused.
pub(crate) async fn microphone_allowed() -> bool {
    use nsh_android::permissions::{self, Permission};
    let answer = permissions::request(&["android.permission.RECORD_AUDIO"]).await;
    matches!(answer.as_deref(), Ok([Permission::Granted]))
}

/// The public Download/Lumtub folder, once the app may write there
/// (`MainActivity.downloadsFolder`): from Android 11 at once, before that
/// after storage access is allowed, which only [ask] asks for. Blocks on
/// file work: not for NSH's main thread.
pub(crate) async fn shared_downloads(ask: bool) -> Option<String> {
    use nsh_android::permissions::{self, Permission};
    let needs = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let downloads = class(env, DOWNLOADS)?;
        env.call_static_method(
            &downloads,
            "needsAccess",
            "(Landroid/content/Context;)Z",
            &[JValue::Object(&context)],
        )?
        .z()
    })
    .ok()?;
    if needs {
        if !ask {
            return None;
        }
        let answer = permissions::request(&["android.permission.WRITE_EXTERNAL_STORAGE"]).await;
        if !matches!(answer.as_deref(), Ok([Permission::Granted])) {
            return None;
        }
    }
    nsh_android::with_env(|env| {
        let downloads = class(env, DOWNLOADS)?;
        let folder = env
            .call_static_method(&downloads, "folder", "()Ljava/lang/String;", &[])?
            .l()?;
        if folder.is_null() {
            return Ok(None);
        }
        let folder = JString::from(folder);
        Ok::<_, Error>(Some(String::from(env.get_string(&folder)?)))
    })
    .ok()
    .flatten()
}

/// Shows a downloaded file to the gallery and file managers.
pub(crate) fn scan_file(path: &str) {
    let done = nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let downloads = class(env, DOWNLOADS)?;
        let path = env.new_string(path)?;
        let done = env.call_static_method(
            &downloads,
            "scan",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(&context), JValue::Object(&path)],
        );
        if done.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        done.map(|_| ())
    });
    if done.is_err() {
        crate::app_warn!("downloads: the media library was not told of a file");
    }
}

/// Wi-Fi's multicast lock, held while this lives.
pub(crate) struct MulticastLock;

impl MulticastLock {
    pub(crate) fn hold() -> Self {
        let done = nsh_android::with_env(|env| {
            let context = app_context().ok_or(Error::NullPtr("context"))?;
            let search = class(env, DEVICE_SEARCH)?;
            let done = env.call_static_method(
                &search,
                "hold",
                "(Landroid/content/Context;)V",
                &[JValue::Object(&context)],
            );
            if done.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            done.map(|_| ())
        });
        if let Err(err) = done {
            crate::app_warn!("cast: no multicast lock: {err}");
        }
        MulticastLock
    }
}

impl Drop for MulticastLock {
    fn drop(&mut self) {
        let _ = nsh_android::with_env(|env| {
            let search = class(env, DEVICE_SEARCH)?;
            let done = env.call_static_method(&search, "release", "()V", &[]);
            if done.is_err() && env.exception_check().unwrap_or(false) {
                let _ = env.exception_clear();
            }
            done.map(|_| ())
        });
    }
}

/// Hands the verified APK at [path] to Android's package installer, which
/// asks the user and then replaces the running app
/// (`io.github.lumtub.nsh.ApkInstaller`, `ApkInstaller.kt`).
pub(crate) fn install_apk(path: &str) -> Result<(), String> {
    nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let installer = class(env, INSTALLER)?;
        let path = env.new_string(path)?;
        let done = env.call_static_method(
            &installer,
            "install",
            "(Landroid/content/Context;Ljava/lang/String;)V",
            &[JValue::Object(&context), JValue::Object(&path)],
        );
        if done.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        done.map(|_| ())
    })
    .map_err(|err| err.to_string())
}

/// Whether Android says the connection is metered, as mobile data is;
/// false when it cannot say.
pub(crate) fn metered() -> bool {
    nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let installer = class(env, INSTALLER)?;
        let answer = env.call_static_method(
            &installer,
            "metered",
            "(Landroid/content/Context;)Z",
            &[JValue::Object(&context)],
        );
        if answer.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        answer?.z()
    })
    .unwrap_or(false)
}

/// Locks the screen to portrait or landscape (`mode` as `portrait` or
/// `landscape`), or lets it rotate with the phone again (any other);
/// whether it was done.
pub(crate) async fn lock_orientation(mode: &str) -> bool {
    let wanted = match mode {
        "portrait" => SENSOR_PORTRAIT,
        "landscape" => SENSOR_LANDSCAPE,
        _ => UNSPECIFIED,
    };
    let done = run_on_main_thread(move || {
        nsh_android::with_env(|env| {
            let Some(activity) = nsh_android::presenting_activity(env)? else {
                return Ok(false);
            };
            set_orientation(env, activity.as_obj(), wanted)?;
            Ok(true)
        })
    })
    .await;
    matches!(done, Ok(Ok(true)))
}

fn set_orientation(env: &mut JNIEnv<'_>, activity: &JObject<'_>, wanted: i32) -> Result<(), Error> {
    env.call_method(
        activity,
        "setRequestedOrientation",
        "(I)V",
        &[JValue::Int(wanted)],
    )?;
    Ok(())
}

/// Asks for the screen's highest refresh rate or gives it back
/// (FrameRate.java). UI thread.
pub(crate) fn smooth_screen(on: bool) {
    let asked = nsh_android::with_env(|env| {
        let Some(activity) = nsh_android::presenting_activity(env)? else {
            return Ok(());
        };
        let rate = class(env, FRAME_RATE)?;
        env.call_static_method(
            &rate,
            "smooth",
            "(Landroid/app/Activity;Z)V",
            &[JValue::Object(activity.as_obj()), JValue::Bool(on.into())],
        )
        .map(|_| ())
    });
    if let Err(err) = asked {
        crate::app_warn!("The screen's refresh rate was not asked for: {err}");
    }
}

/// The screen's brightness, 0 to 1, for `crate::screen_light`
/// (ScreenLight.java). UI thread.
pub(crate) mod screen_light {
    use super::{Error, JValue, class};

    const SCREEN_LIGHT: &str = "io.github.lumtub.nsh.ScreenLight";

    pub(crate) fn now() -> Option<f64> {
        nsh_android::with_env(|env| {
            let activity =
                nsh_android::presenting_activity(env)?.ok_or(Error::NullPtr("activity"))?;
            let light = class(env, SCREEN_LIGHT)?;
            env.call_static_method(
                &light,
                "now",
                "(Landroid/app/Activity;)F",
                &[JValue::Object(activity.as_obj())],
            )?
            .f()
        })
        .map(f64::from)
        .ok()
    }

    /// None: the phone's own setting.
    pub(crate) fn set(light: Option<f64>) {
        let set = nsh_android::with_env(|env| {
            let Some(activity) = nsh_android::presenting_activity(env)? else {
                return Ok(());
            };
            let class = class(env, SCREEN_LIGHT)?;
            env.call_static_method(
                &class,
                "set",
                "(Landroid/app/Activity;F)V",
                &[
                    JValue::Object(activity.as_obj()),
                    JValue::Float(light.unwrap_or(-1.0) as f32),
                ],
            )
            .map(|_| ())
        });
        if let Err(err) = set {
            crate::app_warn!("The screen's brightness was not set: {err}");
        }
    }
}

/// What another app shared and nobody asked for yet (OpenActivity.java).
pub(crate) fn shared_text() -> Option<String> {
    nsh_android::with_env(|env| {
        let open = class(env, OPEN)?;
        let text = env
            .call_static_method(&open, "take", "()Ljava/lang/String;", &[])?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(text))?.into()))
    })
    .ok()
    .flatten()
}

/// Hides the navigation bar, a swipe from the edge showing it for a moment,
/// or shows it again. Before Android 11 it stays.
pub(crate) fn hide_navigation(hidden: bool) {
    /// `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE`.
    const BY_SWIPE: i32 = 2;
    let done = nsh_android::with_env(|env| {
        let system = env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
            .i()?;
        let Some(activity) = nsh_android::presenting_activity(env)?.filter(|_| system >= 30) else {
            return Ok(());
        };
        let window = env
            .call_method(
                activity.as_obj(),
                "getWindow",
                "()Landroid/view/Window;",
                &[],
            )?
            .l()?;
        let bars = env
            .call_method(
                &window,
                "getInsetsController",
                "()Landroid/view/WindowInsetsController;",
                &[],
            )?
            .l()?;
        if bars.is_null() {
            return Ok(());
        }
        let navigation = env
            .call_static_method(
                "android/view/WindowInsets$Type",
                "navigationBars",
                "()I",
                &[],
            )?
            .i()?;
        if hidden {
            let how = [JValue::Int(BY_SWIPE)];
            env.call_method(&bars, "setSystemBarsBehavior", "(I)V", &how)?;
        }
        let change = if hidden { "hide" } else { "show" };
        env.call_method(&bars, change, "(I)V", &[JValue::Int(navigation)])?;
        Ok::<_, Error>(())
    });
    if let Err(e) = done {
        crate::app_warn!("the navigation bar did not change: {e}");
    }
}

/// Runs the async function body [script] in the hidden BotGuard page
/// (`io.github.lumtub.nsh.BotGuardPage`) and answers
/// the string it returns. Blocks until the page answers, at most about 30 s:
/// call it from a blocking thread, never NSH's main one.
pub(crate) fn run_botguard(script: &str) -> Result<String, String> {
    nsh_android::with_env(|env| {
        let context = app_context().ok_or(Error::NullPtr("context"))?;
        let page = class(env, BOT_GUARD)?;
        let script = env.new_string(script)?;
        let answer = env.call_static_method(
            &page,
            "run",
            "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&context), JValue::Object(&script)],
        );
        if answer.is_err() && env.exception_check().unwrap_or(false) {
            // The page's reason is the exception's message.
            let thrown = JObject::from(env.exception_occurred()?);
            env.exception_clear()?;
            let message = env
                .call_method(&thrown, "getMessage", "()Ljava/lang/String;", &[])?
                .l()?;
            if message.is_null() {
                return Ok(Err("The BotGuard page failed".to_owned()));
            }
            let message = JString::from(message);
            return Ok(Err(String::from(env.get_string(&message)?)));
        }
        let text = JString::from(answer?.l()?);
        Ok(Ok(String::from(env.get_string(&text)?)))
    })
    .map_err(|err| err.to_string())?
}

/// Destroys the BotGuard page, if one is open.
pub(crate) fn close_botguard() {
    let _ = nsh_android::with_env(|env| {
        let page = class(env, BOT_GUARD)?;
        let done = env.call_static_method(&page, "close", "()V", &[]);
        if done.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        done.map(|_| ())
    });
}
