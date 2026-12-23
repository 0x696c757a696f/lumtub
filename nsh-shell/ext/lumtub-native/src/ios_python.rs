//! yt-dlp on iOS, as the Flutter app runs it (lib/ios_python.dart): an
//! iOS app may not start other programs, so yt-dlp (the zip app, kept in
//! `components` with the other versions) runs inside the app, each run on
//! a Python thread of its own, in the Python the app carries
//! (`Frameworks/Python.framework` and `python/`, put there by
//! ios/packaging/python.sh). The core's `python.rs` starts the interpreter
//! once and runs `python_runner.py`, which hands what a run prints back
//! through `lumtub_py_emit` and `lumtub_py_exit`: the core posts that to
//! the run's port, which [post] here hands to the run's [Child]. The
//! yt-dlp inside the app is installed as the first version. YouTube's
//! JavaScript challenges are answered by Lumtub's plugin
//! (python/lumtub_jsc.py), registered once for every run, with the core's
//! QuickJS linked into the app.
//!
//! [Command] and [Child] are used as `tokio::process`'s are, so the code
//! that runs yt-dlp is the same as elsewhere.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, ReadBuf};
use tokio::sync::{mpsc, oneshot};

use crate::youtube::message;

/// The core's functions `python_runner.py` and the plugin call, by their
/// addresses (`LUMTUB_CORE_ADDRESSES`): the executable they are linked
/// into keeps its symbols to itself.
fn core_addresses() -> String {
    let emit: unsafe extern "C" fn(i64, i32, *const u8, usize) =
        lumtub_extractor::python::lumtub_py_emit;
    let exit: extern "C" fn(i64, i32) = lumtub_extractor::python::lumtub_py_exit;
    let run: unsafe extern "C" fn(*const u8, usize) -> *mut std::ffi::c_char =
        lumtub_extractor::js::lumtub_js_run;
    let solve: unsafe extern "C" fn(*const u8, usize) -> *mut std::ffi::c_char =
        lumtub_extractor::js::lumtub_js_solve;
    let free: unsafe extern "C" fn(*mut std::ffi::c_char) = lumtub_ffi::lumtub_string_free;
    serde_json::json!({
        "lumtub_py_emit": emit as usize,
        "lumtub_py_exit": exit as usize,
        "lumtub_js_run": run as usize,
        "lumtub_js_solve": solve as usize,
        "lumtub_string_free": free as usize,
    })
    .to_string()
}

/// The plugin, written where the runner loads it from (`LUMTUB_JSC`).
const PLUGIN: &str = include_str!("../../../../python/lumtub_jsc.py");
/// How long the first run of the yt-dlp inside the app may take: Python
/// compiles its modules then.
const FIRST_RUN: Duration = Duration::from_secs(60);
/// What a run reports (python.rs): what it printed, and its exit.
const STDOUT: i64 = 1;
const STDERR: i64 = 2;
const EXIT: i64 = 3;
/// The most a run may print to its error output before the rest is
/// dropped; its answer is read with a limit of its own.
const MAX_ERRORS: usize = 1 << 20;

/// The interpreter and what it needs.
pub(crate) struct Python {
    /// The yt-dlp the app carries, to install when none is there.
    bundled: Option<PathBuf>,
}

static READY: Mutex<Option<Arc<Python>>> = Mutex::new(None);

/// Python, set up the first time; kept once it is ready.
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

/// Points the core at the app's Python; Python itself starts with the
/// first run, on a thread of the core's.
fn prepare() -> Result<Python, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = executable
        .parent()
        .ok_or("the app's folder is unknown")?
        .to_path_buf();
    let library = app.join("Frameworks/Python.framework/Python");
    let home = app.join("python");
    if !library.is_file() || !home.is_dir() {
        return Err("this build carries no Python".to_owned());
    }
    let temporary = std::env::temp_dir().join("python");
    std::fs::create_dir_all(&temporary).map_err(|e| e.to_string())?;
    let text = |path: &Path| path.to_string_lossy().into_owned();
    // The runner and the plugin call back into the app's executable, where
    // the core is linked, at the addresses given. They still open the
    // library `LUMTUB_CORE` names, which no call goes through, so it is the
    // Python framework: dyld has no reason to refuse that one, as it may
    // the app's own executable, and a refusal there stops every run.
    let mut environment = HashMap::from([
        ("LUMTUB_CORE".to_owned(), text(&library)),
        ("LUMTUB_CORE_ADDRESSES".to_owned(), core_addresses()),
        ("LUMTUB_EXECUTABLE".to_owned(), text(&executable)),
        ("SSL_CERT_FILE".to_owned(), text(&home.join("cacert.pem"))),
    ]);
    if let Some(plugin) = install_plugin(&temporary) {
        environment.insert("LUMTUB_JSC".to_owned(), text(&plugin));
    }
    static ROUTED: Once = Once::new();
    // SAFETY: [post] has the signature the core calls, and reads only the
    // messages the core makes (python.rs, http.rs `post`).
    ROUTED.call_once(|| unsafe { lumtub_net::http::lumtub_http_init(post) });
    lumtub_extractor::python::configure(lumtub_extractor::python::Config {
        library: text(&library),
        home: text(&home),
        temporary: text(&temporary),
        environment,
    });
    let bundled = home.join("yt-dlp");
    Ok(Python {
        bundled: bundled.is_file().then_some(bundled),
    })
}

/// Writes the plugin to [folder] and gives back its path
/// (lib/js_challenge_plugin.dart).
fn install_plugin(folder: &Path) -> Option<PathBuf> {
    let file = folder.join("lumtub_jsc.py");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(PLUGIN) {
        let partial = file.with_extension("partial");
        let written =
            std::fs::write(&partial, PLUGIN).and_then(|()| std::fs::rename(&partial, &file));
        if let Err(err) = written {
            crate::app_warn!("Could not set up the yt-dlp challenge plugin: {err}");
            return None;
        }
    }
    Some(file)
}

impl Python {
    /// A run of [script] (a yt-dlp zip app); the caller adds yt-dlp's
    /// arguments.
    pub(crate) fn command(&self, script: &Path) -> Command {
        Command {
            app: script.to_path_buf(),
            args: Vec::new(),
            environment: Vec::new(),
        }
    }

    /// The version [script] reports, when it runs within [timeout].
    pub(crate) async fn version(&self, script: &Path, timeout: Duration) -> Result<String, String> {
        let mut command = self.command(script);
        command.arg("--version");
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        let run = async {
            let mut out = Vec::new();
            let mut err = Vec::new();
            if let Some(stdout) = child.stdout.as_mut() {
                stdout.take(64 * 1024).read_to_end(&mut out).await.ok();
            }
            if let Some(stderr) = child.stderr.as_mut() {
                stderr.take(64 * 1024).read_to_end(&mut err).await.ok();
            }
            let status = child.wait().await.map_err(|e| e.to_string())?;
            Ok::<_, String>((status, out, err))
        };
        let (status, out, err) = tokio::time::timeout(timeout, run)
            .await
            .map_err(|_| "timed out".to_owned())??;
        if !status.success() {
            return Err(String::from_utf8_lossy(&err).trim().to_owned());
        }
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }
}

/// The newest installed yt-dlp, or the one inside the app installed as the
/// first version (`IosPython.bundledYtDlp`).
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
        crate::app_info!("yt-dlp {tag} runs in the app's Python");
        Ok::<_, String>(dest.join("yt-dlp"))
    };
    installed
        .await
        .inspect_err(|err| crate::app_warn!("The bundled yt-dlp does not run: {err}"))
        .ok()
}

/// A yt-dlp run being set up: the zip app, its arguments and the settings
/// it gets in place of environment variables.
pub(crate) struct Command {
    app: PathBuf,
    args: Vec<String>,
    environment: Vec<(String, String)>,
}

impl Command {
    pub(crate) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Command {
        self.args.push(arg.as_ref().to_string_lossy().into_owned());
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        for arg in args {
            self.arg(arg);
        }
        self
    }

    /// A setting the run's Python reads (the run shares the app's
    /// environment, which is never changed while the app runs).
    pub(crate) fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Command {
        self.environment.push((
            key.as_ref().to_string_lossy().into_owned(),
            value.as_ref().to_string_lossy().into_owned(),
        ));
        self
    }

    pub(crate) fn envs<I, K, V>(&mut self, pairs: I) -> &mut Command
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        for (key, value) in pairs {
            self.env(key, value);
        }
        self
    }

    /// Runs read nothing; what they print always comes back.
    pub(crate) fn stdin(&mut self, _: Stdio) -> &mut Command {
        self
    }

    pub(crate) fn stdout(&mut self, _: Stdio) -> &mut Command {
        self
    }

    pub(crate) fn stderr(&mut self, _: Stdio) -> &mut Command {
        self
    }

    /// A run is always stopped when its [Child] goes.
    pub(crate) fn kill_on_drop(&mut self, _: bool) -> &mut Command {
        self
    }

    /// Starts the run. A proxy given as `HTTPS_PROXY` or `ALL_PROXY` goes
    /// into the arguments, as lib/ios_python.dart does.
    pub(crate) fn spawn(&mut self) -> std::io::Result<Child> {
        let setting = |name: &str| {
            self.environment
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        let mut argv = Vec::new();
        if !self.args.iter().any(|a| a == "--proxy")
            && let Some(proxy) = setting("HTTPS_PROXY").or_else(|| setting("ALL_PROXY"))
        {
            argv.extend(["--proxy".to_owned(), proxy]);
        }
        argv.extend(self.args.iter().cloned());
        // Lumtub's own settings for the run (none of Python's: the
        // interpreter is shared and set up once).
        let environment: serde_json::Map<String, serde_json::Value> = self
            .environment
            .iter()
            .filter(|(key, _)| key.starts_with("LUMTUB_"))
            .map(|(key, value)| (key.clone(), value.clone().into()))
            .collect();
        let request = serde_json::json!({
            "app": self.app.to_string_lossy(),
            "argv": argv,
            "environment": environment,
        });
        let port = NEXT_PORT.fetch_add(1, Ordering::Relaxed);
        let (out, out_rx) = mpsc::unbounded_channel();
        let (err, err_rx) = mpsc::unbounded_channel();
        let (exit, exit_rx) = oneshot::channel();
        routes().lock().expect("lock poisoned by a panic").insert(
            port,
            Route {
                out,
                err,
                err_bytes: 0,
                exit: Some(exit),
            },
        );
        if !lumtub_extractor::python::start(port, request.to_string()) {
            routes()
                .lock()
                .expect("lock poisoned by a panic")
                .remove(&port);
            return Err(std::io::Error::other("the run could not be started"));
        }
        Ok(Child {
            stdout: Some(Pipe::new(out_rx)),
            stderr: Some(Pipe::new(err_rx)),
            port,
            exit: Some(exit_rx),
            code: None,
        })
    }
}

/// A run in progress, used as `tokio::process::Child` is.
pub(crate) struct Child {
    pub(crate) stdout: Option<Pipe>,
    pub(crate) stderr: Option<Pipe>,
    port: i64,
    exit: Option<oneshot::Receiver<i32>>,
    code: Option<i32>,
}

impl Child {
    /// No process: a run has no id of the system's.
    pub(crate) fn id(&self) -> Option<u32> {
        None
    }

    /// Waits for the run to end.
    pub(crate) async fn wait(&mut self) -> std::io::Result<ExitStatus> {
        if self.code.is_none() {
            let exit = self
                .exit
                .take()
                .ok_or_else(|| std::io::Error::other("already waited for"))?;
            self.code = Some(exit.await.unwrap_or(-9));
        }
        Ok(status(self.code.unwrap_or(-9)))
    }

    /// Interrupts the run: Python stops it at its next line, and its exit
    /// comes at once.
    pub(crate) fn start_kill(&mut self) -> std::io::Result<()> {
        if self.code.is_none() {
            lumtub_extractor::python::kill(self.port);
        }
        Ok(())
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        // Still running, or not waited for: stopped, as `kill_on_drop`.
        let running = self.code.is_none()
            && routes()
                .lock()
                .expect("lock poisoned by a panic")
                .contains_key(&self.port);
        if running {
            lumtub_extractor::python::kill(self.port);
        }
    }
}

/// [code] as a process's status: a negative one as the signal it stands
/// for (-9: killed).
fn status(code: i32) -> ExitStatus {
    if code < 0 {
        ExitStatus::from_raw(code.saturating_neg() & 0x7f)
    } else {
        ExitStatus::from_raw((code & 0xff) << 8)
    }
}

/// What a run prints, read as a process's pipe is.
pub(crate) struct Pipe {
    chunks: mpsc::UnboundedReceiver<Vec<u8>>,
    pending: Vec<u8>,
    at: usize,
}

impl Pipe {
    fn new(chunks: mpsc::UnboundedReceiver<Vec<u8>>) -> Pipe {
        Pipe {
            chunks,
            pending: Vec::new(),
            at: 0,
        }
    }
}

impl AsyncRead for Pipe {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        while self.at >= self.pending.len() {
            match self.chunks.poll_recv(cx) {
                Poll::Ready(Some(chunk)) => {
                    self.pending = chunk;
                    self.at = 0;
                }
                // The run ended: the end of what it printed.
                Poll::Ready(None) => return Poll::Ready(Ok(())),
                Poll::Pending => return Poll::Pending,
            }
        }
        let this = &mut *self;
        let count = buf.remaining().min(this.pending.len() - this.at);
        buf.put_slice(&this.pending[this.at..this.at + count]);
        this.at += count;
        Poll::Ready(Ok(()))
    }
}

/// Where a run's output goes until it ends.
struct Route {
    out: mpsc::UnboundedSender<Vec<u8>>,
    err: mpsc::UnboundedSender<Vec<u8>>,
    err_bytes: usize,
    exit: Option<oneshot::Sender<i32>>,
}

/// The runs going on, by port. Port numbers start high: nothing else of
/// the core posts to ports here.
static NEXT_PORT: AtomicI64 = AtomicI64::new(1 << 40);

fn routes() -> &'static Mutex<HashMap<i64, Route>> {
    static ROUTES: std::sync::OnceLock<Mutex<HashMap<i64, Route>>> = std::sync::OnceLock::new();
    ROUTES.get_or_init(Mutex::default)
}

/// `Dart_CObject`, as the core builds its messages (http.rs `post`).
#[repr(C)]
struct Message {
    kind: i32,
    value: Value,
}

#[repr(C)]
union Value {
    int: i64,
    array: Array,
    bytes: Bytes,
    _size: [u64; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Array {
    length: isize,
    values: *mut *mut Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Bytes {
    kind: i32,
    length: isize,
    values: *const u8,
}

const KIND_INT64: i32 = 3;
const KIND_ARRAY: i32 = 6;
const KIND_BYTES: i32 = 7;

/// The core's messages for a run (`[1, bytes]`, `[2, bytes]`, `[3,
/// code]`), from any thread; false for a port that is not a run's.
///
/// # Safety
/// [message] is null or a message the core made, alive for this call.
unsafe extern "C" fn post(port: i64, message: *mut lumtub_net::http::CObject) -> bool {
    let message = message.cast::<Message>();
    if message.is_null() {
        return false;
    }
    // SAFETY: the core's message, laid out as `Message` (http.rs).
    let message = unsafe { &*message };
    if message.kind != KIND_ARRAY {
        return false;
    }
    // SAFETY: an array message's value is its array.
    let array = unsafe { message.value.array };
    if array.length != 2 || array.values.is_null() {
        return false;
    }
    // SAFETY: the array holds `length` pointers to messages.
    let (first, second) = unsafe { (&**array.values, &**array.values.add(1)) };
    if first.kind != KIND_INT64 {
        return false;
    }
    // SAFETY: an int64 message's value is its number.
    let what = unsafe { first.value.int };
    let mut routes = routes().lock().expect("lock poisoned by a panic");
    let Some(route) = routes.get_mut(&port) else {
        return false;
    };
    match (what, second.kind) {
        (STDOUT | STDERR, KIND_BYTES) => {
            // SAFETY: a typed data message's value is its bytes.
            let bytes = unsafe { second.value.bytes };
            if bytes.values.is_null() || bytes.length <= 0 {
                return true;
            }
            // SAFETY: `length` bytes at `values`, alive for this call.
            let data =
                unsafe { std::slice::from_raw_parts(bytes.values, bytes.length.unsigned_abs()) };
            if what == STDOUT {
                let _ = route.out.send(data.to_vec());
            } else if route.err_bytes < MAX_ERRORS {
                route.err_bytes = route.err_bytes.saturating_add(data.len());
                let _ = route.err.send(data.to_vec());
            }
        }
        (EXIT, KIND_INT64) => {
            // SAFETY: an int64 message's value is its number.
            let code = unsafe { second.value.int };
            if let Some(mut route) = routes.remove(&port)
                && let Some(exit) = route.exit.take()
            {
                let _ = exit.send(i32::try_from(code).unwrap_or(1));
            }
        }
        _ => return false,
    }
    true
}

// The layout the core's messages have (http.rs `CObject`).
const _: () = assert!(std::mem::size_of::<Message>() == 48);
