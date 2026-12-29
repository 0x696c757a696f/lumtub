//! Signing in to YouTube in a browser window of its own: Edge, or the
//! default browser when it is Chromium-based or Firefox, or Chrome, or
//! Firefox, opened with a fresh profile of its own. The user signs in there
//! as on any browser and closes the window; the profile is then opened again
//! without a window, its YouTube cookies are read through the DevTools port
//! (Chromium) or the WebDriver BiDi port (Firefox) on 127.0.0.1 and the
//! profile is deleted. The user's own browser profiles are never opened.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zeroize::Zeroize;

use crate::web_account::Jar;

/// What every Chromium window of the sign-in is opened with. Google binds
/// a session that Chrome on Windows signs in to the profile's own key
/// (Device Bound Session Credentials) and keeps it alive only while that
/// profile refreshes it; the profile is deleted once the cookies are read,
/// so such a session ends within hours. Without the binding the session
/// lasts as it did before.
const CHROMIUM_FLAGS: [&str; 4] = [
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-sync",
    "--disable-features=EnableBoundSessionCredentials,DeviceBoundSessions",
];

/// The largest DevTools message read; cookie lists are far smaller.
const MESSAGE_LIMIT: u64 = 64 << 20;

/// Where the browser lands: Google's sign-in, going on to YouTube's.
pub const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?service=youtube&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26app%3Ddesktop%26next%3Dhttps%253A%252F%252Fwww.youtube.com%252F";

/// Bumped by every new sign-in and by cancelling, so an older one stops.
pub static ATTEMPT: AtomicU64 = AtomicU64::new(0);

/// How long the user has to sign in.
const PATIENCE: Duration = Duration::from_secs(15 * 60);

/// Executable names of Chromium-based browsers, which take the flags used here.
const CHROMIUM: [&str; 8] = [
    "msedge.exe",
    "chrome.exe",
    "brave.exe",
    "vivaldi.exe",
    "chromium.exe",
    "opera.exe",
    "thorium.exe",
    "browser.exe",
];

/// Whether [exe] is Firefox, which is driven through WebDriver BiDi.
pub fn is_firefox(exe: &Path) -> bool {
    let path = exe.to_string_lossy().to_ascii_lowercase();
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    matches!(
        name.strip_suffix(".exe").unwrap_or(name),
        "firefox" | "org.mozilla.firefox"
    )
}

pub fn is_chromium(exe: &Path) -> bool {
    let path = exe.to_string_lossy().to_ascii_lowercase();
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    // Yandex's is browser.exe; Opera's launcher is launcher.exe.
    match name {
        "browser.exe" => path.contains("yandex"),
        "launcher.exe" => path.contains("opera"),
        _ => CHROMIUM.contains(&name),
    }
}

/// macOS: Chromium-based browsers in Applications, the user's own first,
/// then Firefox.
#[cfg(target_os = "macos")]
pub fn find_browser() -> Option<PathBuf> {
    const APPS: [&str; 5] = [
        "Google Chrome",
        "Microsoft Edge",
        "Brave Browser",
        "Chromium",
        "Vivaldi",
    ];
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }
    roots.push(PathBuf::from("/Applications"));
    APPS.iter()
        .find_map(|app| {
            roots
                .iter()
                .map(|root| root.join(format!("{app}.app/Contents/MacOS/{app}")))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            roots
                .iter()
                .map(|root| root.join("Firefox.app/Contents/MacOS/firefox"))
                .find(|p| p.is_file())
        })
}

/// Linux: Chromium-based browsers on the PATH, as their packages name
/// them (Snap's among them), then those installed from Flathub, then
/// Firefox the same way.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn find_browser() -> Option<PathBuf> {
    const NAMES: [&str; 9] = [
        "google-chrome-stable",
        "google-chrome",
        "microsoft-edge-stable",
        "microsoft-edge",
        "brave-browser",
        "brave",
        "chromium",
        "chromium-browser",
        "vivaldi-stable",
    ];
    const FLATPAKS: [&str; 5] = [
        "com.google.Chrome",
        "com.microsoft.Edge",
        "com.brave.Browser",
        "org.chromium.Chromium",
        "com.vivaldi.Vivaldi",
    ];
    let mut folders: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    // Snap's commands, also when the PATH Lumtub was started with lacks them.
    folders.push(PathBuf::from("/snap/bin"));
    let mut exports = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        exports.push(PathBuf::from(home).join(".local/share/flatpak/exports/bin"));
    }
    exports.push(PathBuf::from("/var/lib/flatpak/exports/bin"));
    let first = |names: &[&str], folders: &[PathBuf]| {
        names.iter().find_map(|name| {
            folders
                .iter()
                .map(|folder| folder.join(name))
                .find(|p| p.is_file())
        })
    };
    first(&NAMES, &folders)
        .or_else(|| first(&FLATPAKS, &exports))
        .or_else(|| first(&["firefox"], &folders))
        .or_else(|| first(&["org.mozilla.firefox"], &exports))
}

/// The browser to open: the default browser if it is Firefox, else Edge,
/// then the default browser if it is Chromium-based, then Chrome, then
/// Firefox.
#[cfg(windows)]
pub fn find_browser() -> Option<PathBuf> {
    let installed = |parts: &[&str]| {
        ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|root| {
                parts
                    .iter()
                    .fold(PathBuf::from(root), |p, part| p.join(part))
            })
            .find(|p| p.is_file())
    };
    let default = default_browser();
    default
        .clone()
        .filter(|p| is_firefox(p))
        .or_else(|| installed(&["Microsoft", "Edge", "Application", "msedge.exe"]))
        .or_else(|| app_path("msedge.exe"))
        .or_else(|| default.filter(|p| is_chromium(p)))
        .or_else(|| installed(&["Google", "Chrome", "Application", "chrome.exe"]))
        .or_else(|| app_path("chrome.exe"))
        .or_else(|| installed(&["Mozilla Firefox", "firefox.exe"]))
        .or_else(|| app_path("firefox.exe"))
}

/// Where [name] is installed, as its installer registered under App Paths.
#[cfg(windows)]
fn app_path(name: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    let key: Vec<u16> =
        format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{name}\0")
            .encode_utf16()
            .collect();
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .find_map(|root| {
            let mut buffer = [0u16; 1024];
            let mut size = std::mem::size_of_val(&buffer) as u32;
            // SAFETY: [key] is NUL-terminated and [buffer] holds [size] bytes.
            let status = unsafe {
                RegGetValueW(
                    root,
                    key.as_ptr(),
                    std::ptr::null(),
                    RRF_RT_REG_SZ,
                    std::ptr::null_mut(),
                    buffer.as_mut_ptr().cast(),
                    &mut size,
                )
            };
            if status != 0 {
                return None;
            }
            let end = buffer.iter().position(|&c| c == 0).unwrap_or(0);
            let path = String::from_utf16_lossy(&buffer[..end]);
            Some(PathBuf::from(path.trim_matches('"'))).filter(|p| p.is_file())
        })
}

#[cfg(windows)]
fn default_browser() -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::{
        ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW,
    };
    let scheme: Vec<u16> = "https\0".encode_utf16().collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the strings are NUL-terminated and [buffer] holds [length] characters.
    let status = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            scheme.as_ptr(),
            verb.as_ptr(),
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    if status != 0 {
        return None;
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(0);
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..end]))).filter(|p| p.is_file())
}

/// The browser's name for messages, from its executable.
pub fn browser_name(exe: &Path) -> String {
    let name = exe
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("browser")
        .to_ascii_lowercase();
    match name.as_str() {
        "msedge" | "microsoft edge" | "microsoft-edge" | "microsoft-edge-stable" => {
            "Microsoft Edge".into()
        }
        "chrome" | "google chrome" | "google-chrome" | "google-chrome-stable" => {
            "Google Chrome".into()
        }
        "brave" | "brave browser" | "brave-browser" => "Brave".into(),
        "vivaldi" | "vivaldi-stable" => "Vivaldi".into(),
        "chromium" | "chromium-browser" => "Chromium".into(),
        "com.google" => "Google Chrome".into(),
        "com.microsoft" => "Microsoft Edge".into(),
        "com.brave" => "Brave".into(),
        "org.chromium" => "Chromium".into(),
        "com.vivaldi" => "Vivaldi".into(),
        "firefox" | "org.mozilla" => "Mozilla Firefox".into(),
        "opera" | "launcher" => "Opera".into(),
        _ => name,
    }
}

/// A minimal WebSocket client for the browser's DevTools or WebDriver BiDi
/// port, which only ever listens on 127.0.0.1.
struct Socket {
    stream: TcpStream,
    next: u64,
}

impl Socket {
    fn connect(port: u16, path: &str) -> std::io::Result<Socket> {
        let mut stream = TcpStream::connect(("127.0.0.1", port))?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_nodelay(true)?;
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )?;
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte)? == 0 || head.len() > 8192 {
                return Err(std::io::Error::other(
                    "the browser closed the DevTools connection",
                ));
            }
            head.push(byte[0]);
        }
        if !head.starts_with(b"HTTP/1.1 101") {
            return Err(std::io::Error::other(
                "the browser refused the DevTools connection",
            ));
        }
        Ok(Socket { stream, next: 1 })
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
        let mut frame = vec![0x80 | opcode];
        match payload.len() {
            n if n < 126 => frame.push(0x80 | n as u8),
            n if n <= 0xffff => {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                frame.push(0x80 | 127);
                frame.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        let mask = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos())
            ^ 0x5a17_c3e9)
            .to_be_bytes();
        frame.extend_from_slice(&mask);
        frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.stream.write_all(&frame)
    }

    /// The next whole text message.
    fn receive(&mut self) -> std::io::Result<Vec<u8>> {
        let mut message = Vec::new();
        loop {
            let mut head = [0u8; 2];
            self.stream.read_exact(&mut head)?;
            let opcode = head[0] & 0x0f;
            let mut length = (head[1] & 0x7f) as u64;
            if length == 126 {
                let mut bytes = [0u8; 2];
                self.stream.read_exact(&mut bytes)?;
                length = u16::from_be_bytes(bytes) as u64;
            } else if length == 127 {
                let mut bytes = [0u8; 8];
                self.stream.read_exact(&mut bytes)?;
                length = u64::from_be_bytes(bytes);
            }
            // A message may come in many frames; the whole is held to the
            // same limit as one.
            if length > MESSAGE_LIMIT || message.len() as u64 + length > MESSAGE_LIMIT {
                message.zeroize();
                return Err(std::io::Error::other("the browser sent too much"));
            }
            let mut payload = vec![0u8; length as usize];
            self.stream.read_exact(&mut payload)?;
            match opcode {
                0x8 => {
                    return Err(std::io::Error::other(
                        "the browser closed the DevTools connection",
                    ));
                }
                0x9 => self.send(0xa, &payload)?,
                0x0..=0x2 => {
                    message.extend_from_slice(&payload);
                    payload.zeroize();
                    if head[0] & 0x80 != 0 {
                        return Ok(message);
                    }
                }
                _ => {}
            }
        }
    }

    /// Calls DevTools [method]; its answer's raw bytes, to be wiped by the caller.
    fn call(&mut self, method: &str, params: Value) -> std::io::Result<Vec<u8>> {
        let id = self.next;
        self.next += 1;
        self.send(
            0x1,
            json!({"id": id, "method": method, "params": params})
                .to_string()
                .as_bytes(),
        )?;
        loop {
            let mut message = self.receive()?;
            let answer: Value = serde_json::from_slice(&message).unwrap_or_default();
            if answer.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(message);
            }
            message.zeroize();
        }
    }
}

/// The youtube.com cookies in a DevTools `Storage.getCookies` or a
/// WebDriver BiDi `storage.getCookies` answer; BiDi gives a value as
/// `{"type": "string", "value": ...}`.
pub fn youtube_cookies(answer: &[u8]) -> Jar {
    let value: Value = serde_json::from_slice(answer).unwrap_or_default();
    let mut jar = Jar::default();
    for cookie in value
        .pointer("/result/cookies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let domain = cookie
            .get("domain")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim_start_matches('.');
        if domain != "youtube.com" && !domain.ends_with(".youtube.com") {
            continue;
        }
        let value = cookie
            .get("value")
            .and_then(|v| match v.get("type").and_then(Value::as_str) {
                Some("string") => v.get("value").and_then(Value::as_str),
                Some(_) => None,
                None => v.as_str(),
            });
        if let (Some(name), Some(value)) = (cookie.get("name").and_then(Value::as_str), value) {
            jar.set(name, value);
        }
    }
    jar
}

/// Whether YouTube has finished signing the browser in: it has the API
/// cookies and its own sign-in one.
pub fn finished(jar: &Jar) -> bool {
    jar.signed_in() && jar.get("LOGIN_INFO").is_some()
}

/// The DevTools port and path in the browser's "DevTools listening on
/// ws://127.0.0.1:<port>/<path>" line.
fn listening(said: &str) -> Option<(u16, String)> {
    let address = said
        .lines()
        .find_map(|l| l.trim().strip_prefix("DevTools listening on ws://"))?;
    let (host, path) = address.split_once('/')?;
    let port = host.rsplit_once(':')?.1.parse().ok()?;
    Some((port, format!("/{path}")))
}

/// The port in Firefox's "WebDriver BiDi listening on ws://127.0.0.1:<port>"
/// line.
fn bidi_listening(said: &str) -> Option<u16> {
    let address = said.lines().find_map(|l| {
        l.trim()
            .split_once("WebDriver BiDi listening on ws://")
            .map(|(_, a)| a)
    })?;
    let host = address.split('/').next()?;
    host.rsplit_once(':')?
        .1
        .trim()
        .parse()
        .ok()
        .filter(|&port| port != 0)
}

/// Why a WebDriver BiDi answer is an error, if it is one.
fn bidi_error(answer: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(answer).unwrap_or_default();
    if value.get("type").and_then(Value::as_str) != Some("error") {
        return None;
    }
    let text = |key| value.get(key).and_then(Value::as_str).unwrap_or("");
    Some(format!("{}: {}", text("error"), text("message")))
}

/// The DevTools port and path the browser wrote into its profile.
fn devtools(profile: &Path) -> Option<(u16, String)> {
    let text = std::fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
    let mut lines = text.lines();
    let port = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim().to_owned();
    Some((port, path))
}

pub enum Outcome {
    SignedIn(Jar),
    /// The window was closed before signing in, or the user cancelled.
    Closed,
    Failed(String),
}

/// The sign-in's own profile folder. A browser from Snap or Flatpak may
/// write only inside its own folder in the home directory, so its profile
/// goes there; any other gets one under [folder].
fn profile_for(exe: &Path, folder: &Path) -> PathBuf {
    let path = exe.to_string_lossy();
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home {
        Some(home) if path.starts_with("/snap/bin/") => home
            .join("snap")
            .join(&name)
            .join("common")
            .join("lumtub-sign-in"),
        Some(home) if path.contains("/flatpak/exports/bin/") => home
            .join(".var")
            .join("app")
            .join(&name)
            .join("lumtub-sign-in"),
        _ => folder.join("browser-sign-in"),
    }
}

fn remove_profile(profile: &Path) {
    for _ in 0..20 {
        if std::fs::remove_dir_all(profile).is_ok() || !profile.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn close(browser: &mut Child, profile: &Path, socket: Option<&mut Socket>, method: &str) {
    if let Some(socket) = socket {
        let _ = socket.call(method, json!({}));
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if !matches!(browser.try_wait(), Ok(None)) && !profile_in_use(profile) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = browser.kill();
    let _ = browser.wait();
}

/// Whether a browser still has [profile] open. Chromium holds `lockfile`
/// open without delete sharing on Windows and deletes it on exit; elsewhere
/// it keeps the `SingletonLock` link. Firefox holds `parent.lock` on Windows
/// and keeps the `lock` link elsewhere.
fn profile_in_use(profile: &Path) -> bool {
    if cfg!(windows) {
        ["lockfile", "parent.lock"]
            .iter()
            .map(|name| profile.join(name))
            .any(|lock| lock.exists() && std::fs::remove_file(&lock).is_err())
    } else {
        ["SingletonLock", "lock"]
            .iter()
            .any(|name| profile.join(name).symlink_metadata().is_ok())
    }
}

/// Waits for the browser to let go of [profile]; false when this sign-in
/// was cancelled or took too long. The process started may hand the window
/// to another one and exit at once, so its exit alone says nothing.
fn wait_closed(
    browser: &mut Child,
    profile: &Path,
    current: impl Fn() -> bool,
    patience: Duration,
) -> bool {
    let begun = Instant::now();
    let mut seen = false;
    loop {
        let exited = !matches!(browser.try_wait(), Ok(None));
        if profile_in_use(profile) {
            seen = true;
        } else if exited && (seen || begun.elapsed() > Duration::from_secs(20)) {
            return true;
        }
        if !current() || begun.elapsed() > patience {
            let _ = browser.kill();
            let _ = browser.wait();
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Opens [profile] again in [exe] without a window and reads its YouTube
/// cookies through the DevTools port, or the WebDriver BiDi port for
/// Firefox. An empty error: cancelled.
fn read_profile(exe: &Path, profile: &Path, current: impl Fn() -> bool) -> Result<Jar, String> {
    let firefox = is_firefox(exe);
    let _ = std::fs::remove_file(profile.join("DevToolsActivePort"));
    let mut command = Command::new(exe);
    if firefox {
        command
            .args(["-headless", "-no-remote", "-profile"])
            .arg(profile)
            .args(["--remote-debugging-port", "0", "about:blank"]);
    } else {
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(["--headless=new", "--remote-debugging-port=0"])
            .args(CHROMIUM_FLAGS)
            .arg("about:blank");
    }
    let mut browser = command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not open {}: {e}", browser_name(exe)))?;
    // The browser names its DevTools address on stderr as well as in the
    // profile; what it says there also tells why it did not start.
    let said = Arc::new(Mutex::new(String::new()));
    if let Some(stderr) = browser.stderr.take() {
        let said = said.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut said = said.lock().expect("lock poisoned by a panic");
                if said.len() < 16 * 1024 {
                    said.push_str(&line);
                    said.push('\n');
                }
            }
        });
    }
    let heard = || said.lock().map(|s| s.clone()).unwrap_or_default();
    let begun = Instant::now();
    let failed = loop {
        if !current() {
            break String::new();
        }
        let address = if firefox {
            bidi_listening(&heard()).map(|port| (port, "/session".to_owned()))
        } else {
            devtools(profile).or_else(|| listening(&heard()))
        };
        if let Some(Ok(mut socket)) = address.map(|(port, path)| Socket::connect(port, &path)) {
            let read = if firefox {
                read_bidi(&mut socket)
            } else {
                read_devtools(&mut socket)
            };
            close(
                &mut browser,
                profile,
                Some(&mut socket),
                if firefox {
                    "browser.close"
                } else {
                    "Browser.close"
                },
            );
            return read;
        }
        // Like the window, the process started may hand over to another
        // and exit; only a profile nothing holds says it has gone.
        let gone = !matches!(browser.try_wait(), Ok(None))
            && !profile_in_use(profile)
            && begun.elapsed() > Duration::from_secs(10);
        if gone || begun.elapsed() > Duration::from_secs(30) {
            let last = heard()
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.chars().take(200).collect::<String>());
            break match last {
                Some(last) => format!(
                    "{} did not start without a window: {last}",
                    browser_name(exe)
                ),
                None => format!("{} did not start without a window", browser_name(exe)),
            };
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    close(&mut browser, profile, None, "");
    Err(failed)
}

fn read_devtools(socket: &mut Socket) -> Result<Jar, String> {
    match socket.call("Storage.getCookies", json!({})) {
        Ok(mut answer) => {
            let jar = youtube_cookies(&answer);
            answer.zeroize();
            Ok(jar)
        }
        Err(e) => Err(format!("could not read the cookies: {e}")),
    }
}

fn read_bidi(socket: &mut Socket) -> Result<Jar, String> {
    let started = socket
        .call("session.new", json!({"capabilities": {}}))
        .map_err(|e| format!("could not start a session: {e}"))?;
    if let Some(why) = bidi_error(&started) {
        return Err(format!("could not start a session: {why}"));
    }
    match socket.call("storage.getCookies", json!({})) {
        Ok(mut answer) => {
            let read = match bidi_error(&answer) {
                Some(why) => Err(format!("could not read the cookies: {why}")),
                None => Ok(youtube_cookies(&answer)),
            };
            answer.zeroize();
            read
        }
        Err(e) => Err(format!("could not read the cookies: {e}")),
    }
}

/// Settings that keep a fresh Firefox profile from opening welcome pages,
/// asking to be the default browser or talking to the user on the way out.
const FIREFOX_SETTINGS: &str = r#"user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("startup.homepage_welcome_url", "");
user_pref("startup.homepage_welcome_url.additional", "");
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.warnOnQuit", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.sessionstore.resume_from_crash", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("remote.active-protocols", 1);
"#;

/// Opens [exe] with a fresh profile under [folder] at the sign-in page and
/// waits, on this thread, for the user to sign in and close the window.
/// The window is an ordinary one: Google refuses to sign in a browser that
/// has its DevTools port open, so the cookies are read after it closed, by
/// opening the profile again without a window. [opened] runs once the
/// browser is up, [reading] once its window was closed.
pub fn sign_in(
    exe: &Path,
    folder: &Path,
    url: &str,
    opened: impl FnOnce(),
    reading: impl FnOnce(),
) -> Outcome {
    let attempt = ATTEMPT.fetch_add(1, Ordering::SeqCst) + 1;
    let current = || ATTEMPT.load(Ordering::SeqCst) == attempt;
    let firefox = is_firefox(exe);
    let profile = profile_for(exe, folder);
    remove_profile(&profile);
    if std::fs::create_dir_all(&profile).is_err()
        || (firefox && std::fs::write(profile.join("user.js"), FIREFOX_SETTINGS).is_err())
    {
        remove_profile(&profile);
        return Outcome::Failed("could not make the browser's profile folder".into());
    }
    let mut command = Command::new(exe);
    if firefox {
        command
            .args(["-no-remote", "-profile"])
            .arg(&profile)
            .args(["-new-window", url]);
    } else {
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(CHROMIUM_FLAGS)
            .arg("--new-window")
            .arg(url);
    }
    let started = command.spawn();
    let mut browser = match started {
        Ok(child) => child,
        Err(e) => {
            remove_profile(&profile);
            return Outcome::Failed(format!("could not open {}: {e}", browser_name(exe)));
        }
    };
    opened();
    let outcome = if !wait_closed(&mut browser, &profile, current, PATIENCE) {
        Outcome::Closed
    } else {
        reading();
        match read_profile(exe, &profile, current) {
            Ok(jar) if finished(&jar) => Outcome::SignedIn(jar),
            Ok(_) => Outcome::Failed("closed before signing in".into()),
            Err(why) if why.is_empty() => Outcome::Closed,
            Err(why) => Outcome::Failed(why),
        }
    };
    remove_profile(&profile);
    outcome
}

/// Stops a sign-in that is waiting.
pub fn cancel() {
    ATTEMPT.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn sandboxed_browsers_get_a_profile_they_may_write() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let folder = Path::new("/data");
        assert_eq!(
            profile_for(Path::new("/snap/bin/chromium"), folder),
            home.join("snap/chromium/common/lumtub-sign-in")
        );
        assert_eq!(
            profile_for(
                Path::new("/var/lib/flatpak/exports/bin/com.google.Chrome"),
                folder
            ),
            home.join(".var/app/com.google.Chrome/lumtub-sign-in")
        );
        assert_eq!(
            profile_for(Path::new("/usr/bin/google-chrome-stable"), folder),
            folder.join("browser-sign-in")
        );
        assert_eq!(
            profile_for(Path::new("/snap/bin/firefox"), folder),
            home.join("snap/firefox/common/lumtub-sign-in")
        );
        assert_eq!(
            profile_for(
                Path::new("/var/lib/flatpak/exports/bin/org.mozilla.firefox"),
                folder
            ),
            home.join(".var/app/org.mozilla.firefox/lumtub-sign-in")
        );
        assert_eq!(
            browser_name(Path::new("/var/lib/flatpak/exports/bin/com.brave.Browser")),
            "Brave"
        );
        assert_eq!(
            browser_name(Path::new(
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
            )),
            "Google Chrome"
        );
    }

    #[test]
    fn knows_chromium_browsers() {
        assert!(is_chromium(Path::new(
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe"
        )));
        assert!(is_chromium(Path::new(
            r"C:\Users\a\AppData\Local\Programs\Opera\launcher.exe"
        )));
        assert!(is_chromium(Path::new(
            r"C:\Users\a\AppData\Local\Yandex\YandexBrowser\Application\browser.exe"
        )));
        assert!(!is_chromium(Path::new(
            r"C:\Program Files\Mozilla Firefox\firefox.exe"
        )));
        assert!(is_firefox(Path::new(
            r"C:\Program Files\Mozilla Firefox\firefox.exe"
        )));
        assert!(is_firefox(Path::new(
            "/Applications/Firefox.app/Contents/MacOS/firefox"
        )));
        assert!(is_firefox(Path::new(
            "/var/lib/flatpak/exports/bin/org.mozilla.firefox"
        )));
        assert!(!is_firefox(Path::new(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        )));
        assert_eq!(
            browser_name(Path::new("/snap/bin/firefox")),
            "Mozilla Firefox"
        );
        assert_eq!(
            browser_name(Path::new(
                "/var/lib/flatpak/exports/bin/org.mozilla.firefox"
            )),
            "Mozilla Firefox"
        );
        assert!(!is_chromium(Path::new(r"C:\Other\browser.exe")));
        assert_eq!(browser_name(Path::new("msedge.exe")), "Microsoft Edge");
    }

    #[test]
    fn reads_youtube_cookies_from_devtools() {
        let answer = json!({"id": 1, "result": {"cookies": [
            {"name": "SAPISID", "value": "a/b", "domain": ".youtube.com"},
            {"name": "SID", "value": "g", "domain": ".google.com"},
            {"name": "LOGIN_INFO", "value": "L", "domain": ".youtube.com"},
            {"name": "PREF", "value": "hl=en", "domain": "www.youtube.com"},
        ]}});
        let jar = youtube_cookies(answer.to_string().as_bytes());
        assert_eq!(jar.header(), "SAPISID=a/b; LOGIN_INFO=L; PREF=hl=en");
        assert!(finished(&jar));
        let mut half = Jar::default();
        half.set("SAPISID", "a");
        assert!(!finished(&half));
    }

    #[test]
    fn reads_youtube_cookies_from_bidi() {
        let answer = json!({"type": "success", "id": 2, "result": {"cookies": [
            {"name": "SAPISID", "value": {"type": "string", "value": "a/b"}, "domain": ".youtube.com"},
            {"name": "SID", "value": {"type": "string", "value": "g"}, "domain": ".google.com"},
            {"name": "LOGIN_INFO", "value": {"type": "string", "value": "L"}, "domain": ".youtube.com"},
            {"name": "BIN", "value": {"type": "base64", "value": "AAE="}, "domain": ".youtube.com"},
            {"name": "PREF", "value": {"type": "string", "value": "hl=en"}, "domain": "www.youtube.com"},
        ]}});
        let jar = youtube_cookies(answer.to_string().as_bytes());
        assert_eq!(jar.header(), "SAPISID=a/b; LOGIN_INFO=L; PREF=hl=en");
        assert!(finished(&jar));
        assert!(youtube_cookies(b"not json").is_empty());
    }

    #[test]
    fn reads_the_bidi_address_and_errors() {
        let said = "console.warn: something\nWebDriver BiDi listening on ws://127.0.0.1:9222\n";
        assert_eq!(bidi_listening(said), Some(9222));
        assert_eq!(
            bidi_listening("WebDriver BiDi listening on ws://127.0.0.1:41000/session\n"),
            Some(41000)
        );
        assert_eq!(
            bidi_listening("DevTools listening on ws://127.0.0.1:41235/devtools/browser/0b1c"),
            None
        );
        assert_eq!(bidi_listening("nothing here"), None);
        let failed =
            json!({"type": "error", "id": 1, "error": "session not created", "message": "busy"});
        assert_eq!(
            bidi_error(failed.to_string().as_bytes()),
            Some("session not created: busy".to_owned())
        );
        assert_eq!(
            bidi_error(
                json!({"type": "success", "id": 1, "result": {}})
                    .to_string()
                    .as_bytes()
            ),
            None
        );
    }

    #[test]
    fn reads_the_devtools_address_from_stderr() {
        let said = "[1:2:ERROR] something\n\nDevTools listening on ws://127.0.0.1:41235/devtools/browser/0b1c\n";
        assert_eq!(
            listening(said),
            Some((41235, "/devtools/browser/0b1c".to_owned()))
        );
        assert_eq!(listening("nothing here"), None);
    }

    #[test]
    fn reads_the_devtools_port_file() {
        let folder = std::env::temp_dir().join(format!("lumtub-devtools-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("DevToolsActivePort"),
            "51234\n/devtools/browser/abc\n",
        )
        .unwrap();
        assert_eq!(
            devtools(&folder),
            Some((51234, "/devtools/browser/abc".into()))
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
