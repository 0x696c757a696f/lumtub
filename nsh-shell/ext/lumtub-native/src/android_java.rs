//! The app's own Java (nsh-shell/android/java, packaged as
//! `.android/lumtub-java.jar` by ci/android-java.sh): the playback
//! service, picture in picture and Python's set-up. A native thread's
//! `FindClass` sees only the system's classes, so they are loaded through
//! the application's class loader.

use nsh_android::jni::JNIEnv;
use nsh_android::jni::objects::{JClass, JObject, JValue};

/// The application's Context, a global reference NSH keeps for the life of
/// the process; none before NSH started.
pub(crate) fn app_context<'a>() -> Option<JObject<'a>> {
    let context = ndk_context::android_context().context();
    // SAFETY: a global reference that outlives the process's JNI calls; a
    // `JObject` only borrows it (it deletes nothing when dropped).
    (!context.is_null()).then(|| unsafe { JObject::from_raw(context.cast()) })
}

/// The app's class [name] (`io.github.lumtub.nsh.Pip`).
pub(crate) fn class<'a>(
    env: &mut JNIEnv<'a>,
    name: &str,
) -> nsh_android::jni::errors::Result<JClass<'a>> {
    let context = app_context().ok_or(nsh_android::jni::errors::Error::NullPtr("context"))?;
    let loader = env
        .call_method(&context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}
