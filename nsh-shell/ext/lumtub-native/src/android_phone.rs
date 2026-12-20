//! What the phone's own system does for the app on Android, as the Flutter
//! app's MainActivity and WebSignInActivity.kt do: Google's sign-in to
//! YouTube in a page of Lumtub's own, whose cookies are the file it hands
//! back (`io.github.lumtub.nsh.WebSignInActivity`,
//! nsh-shell/android/java), and the screen's rotation locked to the way the
//! phone is held (`SystemChrome.setPreferredOrientations`).

use nsh_android::activity::{self, RESULT_OK};
use nsh_android::jni::JNIEnv;
use nsh_android::jni::errors::{Error, Result};
use nsh_android::jni::objects::{JObject, JValue};
use nsh_core::element::run_on_main_thread;

use crate::android_java::{app_context, class};
use crate::android_media::string_extra;

const SIGN_IN: &str = "io.github.lumtub.nsh.WebSignInActivity";
const INSTALLER: &str = "io.github.lumtub.nsh.ApkInstaller";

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

fn set_orientation(env: &mut JNIEnv<'_>, activity: &JObject<'_>, wanted: i32) -> Result<()> {
    env.call_method(
        activity,
        "setRequestedOrientation",
        "(I)V",
        &[JValue::Int(wanted)],
    )?;
    Ok(())
}
