//! yt-dlp on Android, as the Flutter app runs it (lib/android_python.dart,
//! lib/tool_manager.dart `_androidYtDlp`): Android lets an app start only
//! the programs in its own library folder, so yt-dlp (the zip app, kept in
//! `components` with the other versions) runs as an argument of the
//! CPython the APK carries there (`.android/python.aar`, made by
//! ci/android-python.sh). `io.github.lumtub.nsh.PythonSetup` unpacks its
//! standard library once; the yt-dlp inside the APK is installed as the
//! first version. YouTube's JavaScript challenges are answered by
//! Lumtub's yt-dlp plugin (python/lumtub_jsc.py) with the QuickJS of the
//! core linked into this library, as no Deno runs here.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_android::jni::objects::{JObjectArray, JString, JValue};

use crate::android_java::{app_context, class};
use crate::youtube::message;

/// The plugin, written where `--plugin-dirs` finds it.
const PLUGIN: &str = include_str!("../../../../python/lumtub_jsc.py");
/// How long the first run of the yt-dlp inside the APK may take: Python
/// compiles its modules then.
const FIRST_RUN: Duration = Duration::from_secs(60);

/// The interpreter and what it needs.
pub(crate) struct Python {
    /// libpython.so in the library folder: a launcher for CPython's
    /// libpython3.x.so beside it.
    program: PathBuf,
    /// Where Python finds its library and certificates.
    environment: Vec<(String, String)>,
    /// The folder of Lumtub's challenge plugin; none when it could not be
    /// written or the core is missing, and yt-dlp then has no JavaScript.
    plugins: Option<PathBuf>,
    /// The yt-dlp the APK carries, to install when none is there.
    bundled: Option<PathBuf>,
}

static READY: Mutex<Option<Arc<Python>>> = Mutex::new(None);

/// Python, unpacked the first time (a few seconds); kept once it is ready.
pub(crate) async fn python() -> Result<Arc<Python>, String> {
    if let Some(ready) = READY.lock().expect("lock poisoned by a panic").clone() {
        return Ok(ready);
    }
    let failed = || message("Component installation ran into a problem", &[]);
    let python = tokio::task::spawn_blocking(prepare)
        .await
        .map_err(|_| failed())?
        .inspect_err(|err| crate::app_warn!("Python for yt-dlp could not be prepared: {err}"))
        .map_err(|_| failed())?;
    let python = Arc::new(python);
    *READY.lock().expect("lock poisoned by a panic") = Some(Arc::clone(&python));
    Ok(python)
}

/// What `PythonSetup.prepare` answers, as [Python].
fn prepare() -> Result<Python, String> {
    let answer = nsh_android::with_env(|env| {
        let context = app_context().ok_or(nsh_android::jni::errors::Error::NullPtr("context"))?;
        let setup = class(env, "io.github.lumtub.nsh.PythonSetup")?;
        let paths = env
            .call_static_method(
                &setup,
                "prepare",
                "(Landroid/content/Context;)[Ljava/lang/String;",
                &[JValue::Object(&context)],
            )?
            .l()?;
        if paths.is_null() {
            return Ok(None);
        }
        let paths = JObjectArray::from(paths);
        let mut out = Vec::new();
        for i in 0..env.get_array_length(&paths)? {
            let path = JString::from(env.get_object_array_element(&paths, i)?);
            out.push(String::from(env.get_string(&path)?));
        }
        Ok(Some(out))
    })
    .map_err(|err| err.to_string())?
    .ok_or("this package carries no Python")?;
    let [python, home, libraries, certificates, temporary, bundled] = &answer[..] else {
        return Err("PythonSetup answered unexpectedly".to_owned());
    };
    let core = Path::new(libraries).join("libnsh.so");
    let plugins = core
        .exists()
        .then(|| install_plugin(Path::new(temporary)))
        .flatten();
    let path = std::env::var("PATH").unwrap_or_else(|_| "/system/bin".to_owned());
    let mut environment: Vec<(String, String)> = [
        ("PYTHONHOME", home.as_str()),
        ("HOME", home),
        ("LD_LIBRARY_PATH", libraries),
        ("SSL_CERT_FILE", certificates),
        ("TMPDIR", temporary),
        ("PYTHONIOENCODING", "utf-8"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    environment.push(("PATH".to_owned(), format!("{path}:{libraries}")));
    if plugins.is_some() {
        environment.push((
            "LUMTUB_CORE".to_owned(),
            core.to_string_lossy().into_owned(),
        ));
    }
    Ok(Python {
        program: PathBuf::from(python),
        environment,
        plugins,
        bundled: (!bundled.is_empty()).then(|| PathBuf::from(bundled)),
    })
}

/// Writes the plugin under [folder] in the layout `--plugin-dirs` expects
/// and gives back the folder to pass (lib/js_challenge_plugin.dart).
fn install_plugin(folder: &Path) -> Option<PathBuf> {
    let root = folder.join("yt-dlp-plugins");
    let file = root.join("lumtub/yt_dlp_plugins/extractor/lumtub_jsc.py");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(PLUGIN) {
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                let partial = file.with_extension("partial");
                std::fs::write(&partial, PLUGIN)?;
                std::fs::rename(&partial, &file)
            });
        if let Err(err) = written {
            crate::app_warn!("Could not set up the yt-dlp challenge plugin: {err}");
            return None;
        }
    }
    Some(root)
}

impl Python {
    /// Python starting [script] (a yt-dlp zip app), with Lumtub's plugin
    /// folder; the caller adds yt-dlp's arguments.
    pub(crate) fn command(&self, script: &Path) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(&self.program);
        command
            .arg(script)
            .args(lumtub_extractor::ytdlp_tls::ISOLATION);
        if let Some(plugins) = &self.plugins {
            command.arg("--plugin-dirs").arg(plugins);
        }
        command.envs(self.environment.iter().map(|(k, v)| (k, v)));
        command
    }

    /// The version [script] reports, when it runs within [timeout].
    pub(crate) async fn version(&self, script: &Path, timeout: Duration) -> Result<String, String> {
        let run = self
            .command(script)
            .arg("--version")
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(timeout, run)
            .await
            .map_err(|_| "timed out".to_owned())?
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

/// The newest installed yt-dlp, or the one inside the APK installed as the
/// first version (`_zipAppYtDlp`).
pub(crate) async fn ytdlp(python: &Python, components: &Path) -> Option<PathBuf> {
    if let Some(found) = crate::ytdlp::newest(components, "yt-dlp") {
        return Some(found);
    }
    let bundled = python.bundled.as_ref()?;
    let installed = async {
        let version = python.version(bundled, FIRST_RUN).await?;
        let tag = crate::components::safe_tag(&version)?;
        let dest = components.join("yt-dlp").join(tag);
        let partial = components.join("yt-dlp").join(format!("{tag}.partial"));
        let _ = std::fs::remove_dir_all(&partial);
        std::fs::create_dir_all(&partial)
            .and_then(|()| std::fs::copy(bundled, partial.join("yt-dlp")))
            .and_then(|_| std::fs::rename(&partial, &dest))
            .map_err(|e| e.to_string())?;
        crate::app_info!("yt-dlp {tag} runs with Python");
        Ok::<_, String>(dest.join("yt-dlp"))
    };
    installed
        .await
        .inspect_err(|err| crate::app_warn!("The bundled yt-dlp does not run: {err}"))
        .ok()
}
