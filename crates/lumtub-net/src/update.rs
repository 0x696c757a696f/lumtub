//! Lumtub's own updates: whether a GitHub release is newer than the running
//! build, which of its files to download, and the PowerShell script that
//! installs it once Lumtub has exited.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::os::raw::c_char;

use lumtub_ffi::{give_json, text};

/// The `x.y.z` at the start of a version such as `0.2.1-72ec49d`.
pub fn numbers(version: &str) -> Option<[u64; 3]> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut parts = version.splitn(3, '.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let rest = parts.next()?;
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    Some([major, minor, rest[..digits].parse().ok()?])
}

/// Seconds since 1970 of an RFC 3339 time such as GitHub's
/// `2026-10-25T09:39:05Z` or git's `2026-10-25T17:39:05+08:00`.
pub fn unix_seconds(time: &str) -> Option<i64> {
    let b = time.as_bytes();
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let field = |from: usize, to: usize| time.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (field(0, 4)?, field(5, 7)?, field(8, 10)?);
    let (hour, minute, second) = (field(11, 13)?, field(14, 16)?, field(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut zone = &time[19..];
    if let Some(fraction) = zone.strip_prefix('.') {
        zone = fraction.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match zone {
        "Z" | "z" => 0,
        _ if zone.len() == 6 && zone.as_bytes()[3] == b':' => {
            let sign = match zone.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            sign * (zone[1..3].parse::<i64>().ok()? * 3600 + zone[4..6].parse::<i64>().ok()? * 60)
        }
        _ => return None,
    };
    // Days from the civil date, after Howard Hinnant's algorithm.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

/// Whether the release [tag], published at [published], is newer than the
/// running [current] built at [built]: a higher version number, or the same
/// number from another commit published after this build.
pub fn is_newer(current: &str, tag: &str, published: Option<i64>, built: Option<i64>) -> bool {
    let (Some(have), Some(offered)) = (numbers(current), numbers(tag)) else {
        return false;
    };
    if offered != have {
        return offered > have;
    }
    let same_commit = tag.strip_prefix('v').unwrap_or(tag) == current;
    matches!((published, built), (Some(p), Some(b)) if !same_commit && p > b)
}

/// The first version made with NSH instead of Flutter, which asks for a
/// newer system: [OLDEST].
const NSH: [u64; 3] = [0, 3, 0];

/// The oldest system [NSH] runs on, as [system] counts it: macOS 14,
/// Android 8 (API 26), Windows 10 1809 (build 17763).
const OLDEST: u32 = if cfg!(target_os = "macos") {
    14
} else if cfg!(target_os = "android") {
    26
} else if cfg!(windows) {
    17763
} else {
    0
};

/// This system's version: macOS's first number, Android's API level or
/// Windows' build number. None where it cannot be read or no version is
/// asked for.
fn system() -> Option<u32> {
    #[cfg(target_os = "macos")]
    {
        let mut version = [0_u8; 32];
        let mut length = version.len();
        // SAFETY: the name ends with a zero byte, and `version` has the
        // `length` bytes the call may write.
        let failed = unsafe {
            libc::sysctlbyname(
                c"kern.osproductversion".as_ptr(),
                version.as_mut_ptr().cast(),
                &mut length,
                std::ptr::null_mut(),
                0,
            )
        } != 0;
        let text = std::ffi::CStr::from_bytes_until_nul(&version).ok()?;
        let major = text.to_str().ok()?.split('.').next()?;
        if failed { None } else { major.parse().ok() }
    }
    #[cfg(target_os = "android")]
    {
        let mut level = [0_u8; libc::PROP_VALUE_MAX as usize];
        // SAFETY: the name ends with a zero byte, and Android writes at most
        // PROP_VALUE_MAX bytes, the closing zero included.
        unsafe {
            libc::__system_property_get(
                c"ro.build.version.sdk".as_ptr(),
                level.as_mut_ptr().cast(),
            );
        }
        let text = std::ffi::CStr::from_bytes_until_nul(&level).ok()?;
        text.to_str().ok()?.parse().ok()
    }
    #[cfg(windows)]
    {
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
        use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
        // SAFETY: a structure of numbers and characters may be all zero.
        let mut version: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
        version.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        // SAFETY: `version` is writable and says its size.
        (unsafe { RtlGetVersion(&mut version) } == 0).then_some(version.dwBuildNumber)
    }
    #[cfg(not(any(target_os = "macos", target_os = "android", windows)))]
    None
}

/// Whether the release [tag] runs on a system of the version [system],
/// [oldest] being the first that runs [NSH]. One that is too old keeps the
/// last version before it.
fn runs_on(tag: &str, system: Option<u32>, oldest: u32) -> bool {
    numbers(tag) < Some(NSH) || system.is_none_or(|system| system >= oldest)
}

/// The file of a release for [package] (such as `windows-x64-v3`): the
/// portable ZIP or the installer; for Linux (`linux-x64`), the AppImage;
/// for Android (`android-arm64-v8a`), the APK; for macOS (`macos-arm64`),
/// the DMG, whose name says macos14 from [NSH] on, so that copies which do
/// not know [runs_on] find none.
pub fn asset_of<'a>(release: &'a Value, package: &str, portable: bool) -> Option<&'a Value> {
    if package.is_empty() {
        return None;
    }
    let suffix = if package.starts_with("linux-") {
        format!("_{package}.AppImage")
    } else if let Some(cpu) = package.strip_prefix("macos-") {
        let tag = release.get("tag_name").and_then(Value::as_str);
        let nsh = tag.and_then(numbers) >= Some(NSH);
        format!("_macos{}-{cpu}.dmg", if nsh { "14" } else { "" })
    } else if package.starts_with("android-") {
        format!("_{package}.apk")
    } else if portable {
        format!("_{package}.zip")
    } else {
        format!("_{package}-setup.exe")
    };
    release.get("assets")?.as_array()?.iter().find(|asset| {
        asset
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| name.ends_with(&suffix))
    })
}

/// The version in a package's file name, `Lumtub_<version>_<package>.<ext>`.
pub fn package_version(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("Lumtub_")?;
    let (version, _) = rest.split_once('_')?;
    (!version.is_empty()).then_some(version)
}

/// Whether the package [name] is the [offered] version and is newer than
/// the [current] build: a signed name cannot be moved to another release,
/// and an older signed package cannot be installed as an update.
pub fn check_package(name: &str, offered: &str, current: &str) -> Result<(), String> {
    let offered = offered.strip_prefix('v').unwrap_or(offered);
    let Some(version) = package_version(name) else {
        return Err("The update's file name has no version".into());
    };
    if version != offered {
        return Err("The update's package is not the version offered".into());
    }
    let (Some(have), Some(next)) = (numbers(current), numbers(version)) else {
        return Err("The update's version could not be read".into());
    };
    let current = current.strip_prefix('v').unwrap_or(current);
    if next < have || (next == have && version == current) {
        return Err("The update is not newer than this version".into());
    }
    Ok(())
}

/// The signature file published next to [asset]: its `.sig`, with all
/// three signatures (a `.sig3` beside it is the same file, for 0.2.79).
pub fn signature_of<'a>(release: &'a Value, asset: &Value) -> Option<&'a Value> {
    let name = format!("{}.sig", asset.get("name")?.as_str()?);
    release
        .get("assets")?
        .as_array()?
        .iter()
        .find(|other| other.get("name").and_then(Value::as_str) == Some(&name))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Offer<'a> {
    /// Such as `0.2.2-1234567`.
    pub version: &'a str,
    pub page: &'a str,
    pub asset: Option<&'a Value>,
    /// The asset's signature file, `<asset name>.sig`.
    pub signature: Option<&'a Value>,
}

/// The update [release] offers the running build, if it is newer and runs
/// on this system.
pub fn offer<'a>(
    release: &'a Value,
    current: &str,
    built: Option<i64>,
    package: &str,
    portable: bool,
) -> Option<Offer<'a>> {
    let tag = release
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let published = release
        .get("published_at")
        .and_then(Value::as_str)
        .and_then(unix_seconds);
    if !is_newer(current, tag, published, built) || !runs_on(tag, system(), OLDEST) {
        return None;
    }
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let asset = asset_of(release, package, portable).filter(|asset| {
        asset
            .get("name")
            .and_then(Value::as_str)
            .and_then(package_version)
            == Some(version)
    });
    Some(Offer {
        version: tag.strip_prefix('v').unwrap_or(tag),
        page: release
            .get("html_url")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        asset,
        signature: asset.and_then(|asset| signature_of(release, asset)),
    })
}

/// The folder of a Windows path.
fn parent(path: &str) -> &str {
    path.rfind(['\\', '/']).map_or("", |at| &path[..at])
}

/// A PowerShell single-quoted string.
/// [value] as a PowerShell single-quoted string; PowerShell also takes the
/// curly single quotes as quotes, so each is doubled too.
fn quote(value: &str) -> String {
    let mut out = String::from("'");
    for c in value.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    /// The downloaded installer or ZIP.
    pub package: String,
    /// Lumtub's process, waited for.
    pub process_id: u32,
    /// lumtub.exe.
    pub executable: String,
    pub portable: bool,
    pub relaunch: bool,
}

/// A script that waits for Lumtub to end, then runs the installer silently
/// or unpacks the portable ZIP over Lumtub's folder, removes the package and
/// starts Lumtub again when asked. It notes what happened in update.log next
/// to the package.
pub fn script(install: &Install) -> String {
    let package = quote(&install.package);
    let log = quote(&format!("{}\\update.log", parent(&install.package)));
    let folder = parent(&install.executable);
    let mut lines = vec![
        "$ErrorActionPreference = 'Stop'".to_owned(),
        "try {".to_owned(),
        format!(
            "  Wait-Process -Id {} -Timeout 120 -ErrorAction SilentlyContinue",
            install.process_id
        ),
    ];
    if install.portable {
        lines.extend([
            "  $unpacked = Join-Path $env:TEMP ('lumtub-update-' + [guid]::NewGuid())".to_owned(),
            // .NET's own unpacking, not `Expand-Archive`: that is a module
            // found by `PSModulePath`, where a newer PowerShell's copy can
            // stand first and does not load here.
            "  Add-Type -AssemblyName System.IO.Compression.FileSystem".to_owned(),
            format!("  [IO.Compression.ZipFile]::ExtractToDirectory({package}, $unpacked)"),
            // Whether this copy keeps its data beside it is its own to say:
            // the package's marker would move a copy that does not.
            "  Remove-Item -LiteralPath (Join-Path $unpacked 'portable.txt') -Force -ErrorAction SilentlyContinue".to_owned(),
            format!(
                "  Copy-Item -Path (Join-Path $unpacked '*') -Destination {} -Recurse -Force",
                quote(folder)
            ),
            "  Remove-Item -LiteralPath $unpacked -Recurse -Force".to_owned(),
        ]);
    } else {
        // Into the folder this Lumtub runs from, wherever that is, asking
        // for administrator rights only when the folder needs them.
        let setup_log = quote(&format!("{}\\setup.log", parent(&install.package)));
        lines.extend([
            format!("  $folder = {}", quote(folder)),
            "  $elevate = $false".to_owned(),
            "  try { $probe = Join-Path $folder ('.update-' + [guid]::NewGuid()); [IO.File]::WriteAllText($probe, ''); Remove-Item -LiteralPath $probe -Force } catch { $elevate = $true }".to_owned(),
            format!("  $arguments = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS',('/DIR=\"' + $folder + '\"'),('/LOG=\"' + {setup_log} + '\"'))"),
            format!("  if ($elevate) {{ $setup = Start-Process -FilePath {package} -ArgumentList $arguments -Verb RunAs -Wait -PassThru }} else {{ $setup = Start-Process -FilePath {package} -ArgumentList $arguments -Wait -PassThru }}"),
            "  if ($setup.ExitCode -ne 0) { throw \"Setup exited with $($setup.ExitCode)\" }".to_owned(),
        ]);
    }
    lines.extend([
        format!("  Remove-Item -LiteralPath {package} -Force"),
        format!(
            "  \"$(Get-Date -Format o) updated\" | Out-File -FilePath {log} -Append -Encoding utf8"
        ),
        "} catch {".to_owned(),
        format!("  \"$(Get-Date -Format o) $_\" | Out-File -FilePath {log} -Append -Encoding utf8"),
        "}".to_owned(),
    ]);
    if install.relaunch {
        lines.push(format!(
            "Start-Process -FilePath {}",
            quote(&install.executable)
        ));
    }
    lines.join("\r\n")
}

/// Starts Windows PowerShell on the install script at [path] and leaves it
/// running: the script waits for Lumtub to end. Its module path is the
/// system's own, not one a newer PowerShell that started Lumtub left in the
/// environment, and it takes none of Lumtub's open handles.
#[cfg(windows)]
pub fn run_script(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    /// `CREATE_NO_WINDOW`: a console of its own that shows no window. Never
    /// `DETACHED_PROCESS`: without any console Windows PowerShell ends at
    /// once and runs nothing of the script, and with that flag Windows
    /// ignores `CREATE_NO_WINDOW`.
    const NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    std::process::Command::new(
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    )
    .args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(path)
    .env_remove("PSModulePath")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .creation_flags(NO_WINDOW)
    .spawn()
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// No install script runs outside Windows.
#[cfg(not(windows))]
pub fn run_script(_path: &std::path::Path) -> Result<(), String> {
    Err("The install script runs on Windows only".to_owned())
}

/// Starts the install script at the path [json] holds as a JSON string
/// ([run_script]). JSON `{"ok":true}`, or `{"error":…}` when it did not
/// start.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_update_run_script(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(path) = serde_json::from_str::<String>(unsafe { text(json, length) }) else {
        return std::ptr::null_mut();
    };
    give_json(&match run_script(std::path::Path::new(&path)) {
        Ok(()) => serde_json::json!({"ok": true}),
        Err(error) => serde_json::json!({"error": error}),
    })
}

/// The update a GitHub release offers, as JSON `{version, page, asset,
/// signature}`, or JSON `null` when it is not newer or does not run on this
/// system. [json] is `{release, current, built,
/// package, portable}` with `built` in seconds since 1970.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_update_offer(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    struct Ask {
        release: Value,
        current: String,
        built: Option<i64>,
        #[serde(default)]
        package: String,
        #[serde(default)]
        portable: bool,
    }
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(ask) = serde_json::from_str::<Ask>(unsafe { text(json, length) }) else {
        return std::ptr::null_mut();
    };
    give_json(&offer(
        &ask.release,
        &ask.current,
        ask.built,
        &ask.package,
        ask.portable,
    ))
}

/// The installer's arguments: silent, into [folder], waiting for Lumtub's
/// process [process_id] to end, logging to setup.log and noting success in
/// update.log next to the package, and starting Lumtub again when
/// [relaunch]. Read by the installer's own code (lumtub.iss).
pub fn setup_arguments(package: &str, folder: &str, process_id: u32, relaunch: bool) -> String {
    let logs = parent(package);
    let mut arguments = format!(
        "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /DIR=\"{folder}\" /LOG=\"{logs}\\setup.log\" /WAITPID={process_id} /UPDATELOG=\"{logs}\\update.log\""
    );
    if relaunch {
        arguments.push_str(" /RELAUNCH=1");
    }
    arguments
}

/// Whether Lumtub's account can write to [folder], so the installer needs
/// no administrator rights there.
fn writable(folder: &str) -> bool {
    let probe = std::path::Path::new(folder).join(format!(".update-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(windows)]
fn shell_execute(file: &str, arguments: &str, elevate: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const std::ffi::c_void, flags: u32) -> i32;
        fn CoUninitialize();
    }
    /// COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE.
    const COINIT: u32 = 0x2 | 0x4;
    let verb = wide(if elevate { "runas" } else { "open" });
    let file = wide(file);
    let arguments = wide(arguments);
    // SAFETY: the strings outlive the call; COM is set up for this thread
    // (Dart runs this on a worker isolate's thread) and undone after.
    unsafe {
        let com = CoInitializeEx(std::ptr::null(), COINIT) >= 0;
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = arguments.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        let started = if ShellExecuteExW(&mut info) != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().to_string())
        };
        if com {
            CoUninitialize();
        }
        started
    }
}

#[cfg(not(windows))]
fn shell_execute(_file: &str, _arguments: &str, _elevate: bool) -> Result<(), String> {
    Err("Installers run only on Windows".to_owned())
}

/// Starts the installer of [json] (`{package, folder, processId,
/// relaunch}`) directly, asking for administrator rights only when the
/// folder needs them; the installer waits for Lumtub to end. JSON
/// `{"ok":true}`, or `{"error":…}` when it did not start, as when the
/// person declined the administrator prompt.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_update_launch(json: *const u8, length: usize) -> *mut c_char {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Launch {
        package: String,
        folder: String,
        process_id: u32,
        relaunch: bool,
        /// The package's name as the release lists it and its `.sig` file:
        /// checked again here, through a handle that keeps the file from
        /// changing until the installer has started. Without them nothing
        /// starts.
        name: String,
        signature: String,
    }
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(launch) = serde_json::from_str::<Launch>(unsafe { text(json, length) }) else {
        return std::ptr::null_mut();
    };
    let elevate = !writable(&launch.folder);
    let _held =
        match crate::signing::hold_verified(&launch.package, &launch.name, &launch.signature) {
            Ok(file) => file,
            Err(error) => {
                return give_json(
                    &serde_json::json!({"error": error, "elevated": elevate, "rejected": true}),
                );
            }
        };
    let arguments = setup_arguments(
        &launch.package,
        &launch.folder,
        launch.process_id,
        launch.relaunch,
    );
    give_json(&match shell_execute(&launch.package, &arguments, elevate) {
        Ok(()) => serde_json::json!({"ok": true, "elevated": elevate}),
        Err(error) => serde_json::json!({"error": error, "elevated": elevate}),
    })
}

/// The install script for [json], an [Install] as JSON.
///
/// # Safety
/// [json] must point to [length] bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumtub_update_script(json: *const u8, length: usize) -> *mut c_char {
    // SAFETY: `json` points to `length` readable bytes, per this function's `# Safety`.
    let Ok(install) = serde_json::from_str::<Install>(unsafe { text(json, length) }) else {
        return std::ptr::null_mut();
    };
    give_json(&script(&install))
}

#[cfg(test)]
mod tests {
    #[test]
    fn quoted_values_cannot_close_the_string() {
        assert_eq!(super::quote("a'b\u{2019}c"), "'a''b\u{2019}\u{2019}c'");
    }

    use super::*;
    use serde_json::json;

    const BUILT: i64 = 1_761_393_600; // 2025-10-25T12:00:00Z

    #[test]
    fn installer_arguments_wait_log_and_relaunch() {
        let args = setup_arguments(
            r"C:\cache\updates\Lumtub_0.2.6_windows-x64-setup.exe",
            r"D:\Program Files\lumtub",
            42,
            true,
        );
        assert_eq!(
            args,
            r#"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /DIR="D:\Program Files\lumtub" /LOG="C:\cache\updates\setup.log" /WAITPID=42 /UPDATELOG="C:\cache\updates\update.log" /RELAUNCH=1"#
        );
        assert!(!setup_arguments("C:\\a\\b.exe", "D:\\x", 1, false).contains("RELAUNCH"));
    }

    #[test]
    fn a_folder_is_writable_when_a_file_can_be_made_there() {
        let folder = std::env::temp_dir();
        assert!(writable(folder.to_str().unwrap()));
        assert!(!writable("/nonexistent/lumtub"));
    }

    #[test]
    fn reads_rfc3339_times() {
        assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_seconds("2025-10-25T12:00:00Z"), Some(BUILT));
        assert_eq!(unix_seconds("2025-10-25T20:00:00+08:00"), Some(BUILT));
        assert_eq!(unix_seconds("2025-10-25T07:00:00.250-05:00"), Some(BUILT));
        assert_eq!(unix_seconds("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        assert_eq!(unix_seconds("yesterday"), None);
        assert_eq!(unix_seconds("2025-13-01T00:00:00Z"), None);
    }

    #[test]
    fn a_higher_version_is_newer() {
        assert!(is_newer("0.2.1-72ec49d", "v0.2.2-1234567", None, None));
        assert!(is_newer("0.2.1-72ec49d", "v0.3.0-1234567", None, None));
        assert!(is_newer("0.9.9-72ec49d", "v1.0.0-1234567", None, None));
        assert!(!is_newer(
            "0.2.1-72ec49d",
            "v0.2.0-1234567",
            Some(BUILT + 86_400),
            Some(BUILT)
        ));
        assert!(!is_newer("1.0.0-72ec49d", "v0.10.0-1234567", None, None));
    }

    #[test]
    fn the_same_version_is_newer_only_from_a_later_commit() {
        assert!(!is_newer(
            "0.2.1-72ec49d",
            "v0.2.1-72ec49d",
            Some(BUILT + 3600),
            Some(BUILT)
        ));
        assert!(is_newer(
            "0.2.1-aaaaaaa",
            "v0.2.1-72ec49d",
            Some(BUILT + 3600),
            Some(BUILT)
        ));
        assert!(!is_newer(
            "0.2.1-aaaaaaa",
            "v0.2.1-72ec49d",
            Some(BUILT - 3600),
            Some(BUILT)
        ));
        assert!(!is_newer("0.2.1-aaaaaaa", "v0.2.1-72ec49d", None, None));
    }

    #[test]
    fn a_development_build_never_updates() {
        assert!(!is_newer("开发版", "v9.0.0-1234567", None, None));
    }

    fn release() -> Value {
        json!({
            "tag_name": "v0.2.2-1234567",
            "html_url": "https://github.com/0x696c757a696f/lumtub/releases/tag/v0.2.2-1234567",
            "published_at": "2025-10-26T08:00:00Z",
            "assets": [
                {"name": "Lumtub_0.2.2-1234567_windows-x64-v3-setup.exe"},
                {"name": "Lumtub_0.2.2-1234567_windows-x64-v3.zip"},
                {"name": "Lumtub_0.2.2-1234567_windows-x64-setup.exe.sig"},
                {"name": "Lumtub_0.2.2-1234567_windows-x64-setup.exe.sig3"},
                {"name": "Lumtub_0.2.2-1234567_windows-x64-setup.exe"},
                {"name": "Lumtub_0.2.2-1234567_windows-x64.zip"},
                {"name": "Lumtub_0.2.2-1234567_linux-x64.AppImage.sig"},
                {"name": "Lumtub_0.2.2-1234567_linux-x64.AppImage.sig3"},
                {"name": "Lumtub_0.2.2-1234567_linux-x64.AppImage"},
                {"name": "Lumtub_0.2.2-1234567_macos-arm64.dmg"},
                {"name": "Lumtub_0.2.2-1234567_macos-x64.dmg"},
                {"name": "Lumtub_0.2.2-1234567_android-arm64-v8a.apk.sig"},
                {"name": "Lumtub_0.2.2-1234567_android-arm64-v8a.apk"},
                {"name": "Lumtub_0.2.2-1234567_android-armeabi-v7a.apk"},
            ],
        })
    }

    #[test]
    fn a_system_too_old_for_nsh_keeps_the_last_version_before_it() {
        // Lumtub's lowest macOS, its lowest Android, and the first ones with NSH.
        for (system, oldest, runs) in [(12, 14, false), (14, 14, true), (24, 26, false)] {
            assert!(runs_on("v0.2.99-1234567", Some(system), oldest));
            for tag in ["v0.3.0-1234567", "v0.4.0-1234567", "v1.0.0-1234567"] {
                assert_eq!(
                    runs_on(tag, Some(system), oldest),
                    runs,
                    "{tag} on {system}"
                );
            }
        }
        assert!(runs_on("v0.3.0-1234567", None, 14));
        let read = cfg!(any(target_os = "macos", target_os = "android", windows));
        assert_eq!(system().is_some(), read);
        assert!(runs_on("v0.3.0-1234567", system(), OLDEST));
    }

    #[test]
    fn a_mac_takes_the_file_of_the_versions_system() {
        for (tag, taken) in [("v0.2.99-1234567", "macos"), ("v0.3.0-1234567", "macos14")] {
            let version = &tag[1..];
            let file = |system: &str| json!({"name": format!("Lumtub_{version}_{system}-x64.dmg")});
            let release = json!({"tag_name": tag, "assets": [file("macos"), file("macos14")]});
            assert_eq!(asset_of(&release, "macos-x64", false), Some(&file(taken)));
        }
    }

    #[test]
    fn picks_the_package_file() {
        let release = release();
        let name = |package, portable| {
            asset_of(&release, package, portable).and_then(|a| a["name"].as_str())
        };
        assert_eq!(
            name("windows-x64", false),
            Some("Lumtub_0.2.2-1234567_windows-x64-setup.exe")
        );
        assert_eq!(
            name("windows-x64", true),
            Some("Lumtub_0.2.2-1234567_windows-x64.zip")
        );
        assert_eq!(
            name("windows-x64-v3", true),
            Some("Lumtub_0.2.2-1234567_windows-x64-v3.zip")
        );
        assert_eq!(
            name("linux-x64", false),
            Some("Lumtub_0.2.2-1234567_linux-x64.AppImage")
        );
        assert_eq!(name("linux-arm64", false), None);
        assert_eq!(
            name("macos-arm64", false),
            Some("Lumtub_0.2.2-1234567_macos-arm64.dmg")
        );
        assert_eq!(
            name("macos-x64", false),
            Some("Lumtub_0.2.2-1234567_macos-x64.dmg")
        );
        assert_eq!(
            name("android-arm64-v8a", false),
            Some("Lumtub_0.2.2-1234567_android-arm64-v8a.apk")
        );
        assert_eq!(
            name("android-armeabi-v7a", false),
            Some("Lumtub_0.2.2-1234567_android-armeabi-v7a.apk")
        );
        assert_eq!(name("android-x86_64", false), None);
        assert_eq!(name("windows-arm64", false), None);
        assert_eq!(name("", false), None);
    }

    #[test]
    fn offers_a_newer_release() {
        let release = release();
        let offered = offer(&release, "0.2.1-72ec49d", Some(BUILT), "windows-x64", false).unwrap();
        assert_eq!(offered.version, "0.2.2-1234567");
        assert!(offered.page.ends_with("v0.2.2-1234567"));
        assert_eq!(
            offered.asset.unwrap()["name"],
            "Lumtub_0.2.2-1234567_windows-x64-setup.exe"
        );
        assert_eq!(
            offered.signature.unwrap()["name"],
            "Lumtub_0.2.2-1234567_windows-x64-setup.exe.sig"
        );
        assert_eq!(
            offer(&release, "0.2.1-72ec49d", Some(BUILT), "windows-x64", true)
                .unwrap()
                .signature,
            None
        );
        assert_eq!(
            offer(&release, "0.2.2-1234567", Some(BUILT), "windows-x64", false),
            None
        );
        assert_eq!(
            offer(&release, "0.2.2-aaaaaaa", Some(BUILT), "windows-x64", false)
                .unwrap()
                .version,
            "0.2.2-1234567"
        );
    }

    /// The script as Lumtub starts it, on a real package: Windows
    /// PowerShell runs it with no window, it waits for the process named,
    /// unpacks the zip over a folder with a space in its name, leaves the
    /// package's `portable.txt` out, notes the result and starts the
    /// program again.
    #[cfg(windows)]
    #[test]
    fn the_script_runs_unseen_and_puts_the_package_over_the_folder() {
        use std::process::Command;
        let root = std::env::temp_dir().join(format!("lumtub update test {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (folder, updates, fresh) = (
            root.join("lumtub nsh"),
            root.join("updates"),
            root.join("fresh"),
        );
        for made in [&folder, &updates, &fresh.join("nsh")] {
            std::fs::create_dir_all(made).unwrap();
        }
        let starts = |said: &str| format!("@echo {said}> \"%~dp0started.txt\"\r\n");
        std::fs::write(folder.join("version.txt"), "old").unwrap();
        std::fs::write(folder.join("start.cmd"), starts("old")).unwrap();
        std::fs::write(fresh.join("version.txt"), "new").unwrap();
        std::fs::write(fresh.join("start.cmd"), starts("new")).unwrap();
        std::fs::write(fresh.join("nsh").join("app.json"), "{}").unwrap();
        std::fs::write(fresh.join("portable.txt"), "").unwrap();
        let package = updates.join("Lumtub_0.3.0-test_nsh-windows-x64.zip");
        let zipped = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg("Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::CreateFromDirectory($env:FRESH, $env:PACKAGE)")
            .env("FRESH", &fresh)
            .env("PACKAGE", &package)
            .status()
            .unwrap();
        assert!(zipped.success());
        // The process waited for: it ends by itself in a few seconds.
        let mut waited = Command::new("ping.exe")
            .args(["-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let text = script(&Install {
            package: package.to_string_lossy().into_owned(),
            process_id: waited.id(),
            executable: folder.join("start.cmd").to_string_lossy().into_owned(),
            portable: true,
            relaunch: true,
        });
        let file = updates.join("install-update.ps1");
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend_from_slice(text.as_bytes());
        std::fs::write(&file, bytes).unwrap();
        run_script(&file).unwrap();
        let started = folder.join("started.txt");
        let began = std::time::Instant::now();
        while !started.is_file() && began.elapsed() < std::time::Duration::from_secs(90) {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let log = std::fs::read_to_string(updates.join("update.log")).unwrap_or_default();
        assert!(log.trim_end().ends_with("updated"), "update.log: {log:?}");
        assert!(waited.try_wait().unwrap().is_some(), "it did not wait");
        std::thread::sleep(std::time::Duration::from_millis(500));
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        assert_eq!(read("started.txt").trim(), "new");
        assert_eq!(read("version.txt"), "new");
        assert!(folder.join("nsh").join("app.json").is_file());
        assert!(!folder.join("portable.txt").exists());
        assert!(!package.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn installs_silently_after_exit() {
        let script = script(&Install {
            package: r"C:\cache\updates\Lumtub_0.2.2_windows-x64-setup.exe".into(),
            process_id: 42,
            executable: r"C:\Lumtub\lumtub.exe".into(),
            portable: false,
            relaunch: false,
        });
        assert!(script.contains("Wait-Process -Id 42"));
        assert!(script.contains(r"$folder = 'C:\Lumtub'"));
        assert!(script.contains(r#"('/DIR="' + $folder + '"')"#));
        assert!(script.contains(r#"('/LOG="' + 'C:\cache\updates\setup.log' + '"')"#));
        assert!(script.contains(r"Start-Process -FilePath 'C:\cache\updates\Lumtub_0.2.2_windows-x64-setup.exe' -ArgumentList $arguments -Verb RunAs -Wait -PassThru"));
        assert!(script.contains(r"-FilePath 'C:\cache\updates\update.log'"));
        assert!(!script.contains("ExtractToDirectory"));
        assert!(!script.contains(r"Start-Process -FilePath 'C:\Lumtub\lumtub.exe'"));
    }

    #[test]
    fn unpacks_the_portable_zip_and_relaunches() {
        let script = script(&Install {
            package: r"C:\it's\Lumtub_0.2.2_windows-x64.zip".into(),
            process_id: 7,
            executable: r"C:\Lumtub\lumtub.exe".into(),
            portable: true,
            relaunch: true,
        });
        assert!(script.contains(
            r"[IO.Compression.ZipFile]::ExtractToDirectory('C:\it''s\Lumtub_0.2.2_windows-x64.zip', $unpacked)"
        ));
        assert!(!script.contains("Expand-Archive"));
        let marker = script
            .find("portable.txt")
            .expect("the marker stays behind");
        let copy = script.find(r"-Destination 'C:\Lumtub'").expect("the copy");
        assert!(marker < copy);
        assert!(!script.contains("/VERYSILENT"));
        assert!(script.ends_with(r"Start-Process -FilePath 'C:\Lumtub\lumtub.exe'"));
    }

    #[test]
    fn a_package_must_be_the_offered_newer_version() {
        let name = "Lumtub_0.2.3-abc1234_windows-x64.zip";
        assert_eq!(package_version(name), Some("0.2.3-abc1234"));
        assert!(check_package(name, "v0.2.3-abc1234", "0.2.2-1111111").is_ok());
        assert!(check_package(name, "0.2.4-abc1234", "0.2.2-1111111").is_err());
        assert!(check_package(name, "0.2.3-abc1234", "0.2.4-1111111").is_err());
        assert!(check_package(name, "0.2.3-abc1234", "0.2.3-abc1234").is_err());
        assert!(check_package(name, "0.2.3-abc1234", "0.2.3-1111111").is_ok());
        assert!(check_package("setup.exe", "0.2.3-abc1234", "0.2.2").is_err());
    }

    #[test]
    fn an_asset_of_another_version_is_not_offered() {
        let mut release = release();
        release["tag_name"] = json!("v0.2.3-7654321");
        let offered = offer(&release, "0.2.1-0000000", None, "windows-x64", false).unwrap();
        assert!(offered.asset.is_none());
    }
}
