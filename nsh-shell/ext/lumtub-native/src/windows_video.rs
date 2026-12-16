//! What Windows says about video on this PC, for Settings' decoding status
//! (lib/windows_video_info.dart): the graphics adapters' names and whether
//! the Store's VP9 and AV1 extensions are installed. Asked of PowerShell,
//! each question at most [WAIT] long; elsewhere nothing is known.

use nsh_core::prelude::*;

/// What Windows said.
#[derive(Debug, Clone, PartialEq, Default, JsObject)]
pub struct WindowsVideo {
    /// The graphics adapters' names; empty where none could be read.
    pub gpus: Vec<String>,
    /// `present`, `missing` or `unknown`, for the VP9 Video Extensions.
    pub vp9: String,
    /// The same for the AV1 Video Extension.
    pub av1: String,
}

#[cfg(windows)]
mod read {
    use std::path::PathBuf;
    use std::time::Duration;

    /// The longest one question may take.
    const WAIT: Duration = Duration::from_secs(8);
    /// No console window for PowerShell.
    const NO_WINDOW: u32 = 0x0800_0000;

    /// The lines [command] printed, with [package] in its environment
    /// (never in the command's text); none when it failed.
    async fn lines(command: &str, package: Option<&str>) -> Option<Vec<String>> {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut run = tokio::process::Command::new(
            PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        );
        run.args(["-NoProfile", "-NonInteractive", "-Command", command])
            .creation_flags(NO_WINDOW)
            .kill_on_drop(true);
        if let Some(package) = package {
            run.env("LUMTUB_PACKAGE", package);
        }
        let output = tokio::time::timeout(WAIT, run.output()).await.ok()?.ok()?;
        output.status.success().then(|| {
            let mut seen = Vec::new();
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let line = line.trim().to_owned();
                if !line.is_empty() && !seen.contains(&line) {
                    seen.push(line);
                }
            }
            seen
        })
    }

    async fn extension(package: &str) -> String {
        let said = lines(
            "if (Get-AppxPackage -Name $env:LUMTUB_PACKAGE -ErrorAction SilentlyContinue) { 'present' } else { 'missing' }",
            Some(package),
        )
        .await;
        match said.as_deref() {
            Some([word]) if word == "present" || word == "missing" => word.clone(),
            _ => "unknown".to_owned(),
        }
    }

    pub(super) async fn video() -> super::WindowsVideo {
        super::WindowsVideo {
            gpus: lines(
                "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
                None,
            )
            .await
            .unwrap_or_default(),
            vp9: extension("Microsoft.VP9VideoExtensions").await,
            av1: extension("Microsoft.AV1VideoExtension").await,
        }
    }
}

/// What Windows says about video here; on other systems, nothing.
pub(crate) async fn video() -> WindowsVideo {
    #[cfg(windows)]
    {
        read::video().await
    }
    #[cfg(not(windows))]
    {
        WindowsVideo {
            gpus: Vec::new(),
            vp9: "unknown".to_owned(),
            av1: "unknown".to_owned(),
        }
    }
}
