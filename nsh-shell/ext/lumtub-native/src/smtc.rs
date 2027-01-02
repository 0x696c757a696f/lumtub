//! The system's media controls on Windows (SystemMediaTransportControls):
//! the media keys, the volume flyout and the lock screen show the video and
//! control the player, as the Flutter app's runner does (windows/runner).
//! Play, pause and stop act on libmpv straight away; a position the
//! flyout's timeline asks for seeks; next and previous go to the page
//! (`button` event).

use std::sync::{Arc, Mutex};

use serde_json::json;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    SystemMediaTransportControls, SystemMediaTransportControlsButton,
    SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GW_OWNER, GetWindow, GetWindowRect, IsWindowVisible,
};
use windows::core::{BOOL, HSTRING, factory};

use crate::mpv::Mpv;
use crate::player::{Controls, Emit, Shown};

/// 100-nanosecond ticks in a second, WinRT's `TimeSpan` unit.
const TICKS: f64 = 10_000_000.0;

/// The system's media controls for one player.
pub(crate) struct MediaControls {
    controls: SystemMediaTransportControls,
    tokens: (i64, i64),
    shown: Mutex<Shown>,
    /// The speed last told.
    rate: Mutex<f64>,
}

/// The largest visible window of this thread without an owner: the app's.
pub(crate) fn app_window() -> Option<HWND> {
    struct Found(Option<(HWND, i64)>);
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the `Found` below, alive for the enumeration.
        let found = unsafe { &mut *(data.0 as *mut Found) };
        // SAFETY: plain calls on a window handle Windows gave.
        unsafe {
            let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            let mut rect = Default::default();
            if IsWindowVisible(hwnd).as_bool() && !owned && GetWindowRect(hwnd, &mut rect).is_ok() {
                let area = i64::from(rect.right - rect.left) * i64::from(rect.bottom - rect.top);
                if found.0.is_none_or(|(_, best)| area > best) {
                    found.0 = Some((hwnd, area));
                }
            }
        }
        BOOL(1)
    }
    let mut found = Found(None);
    // SAFETY: the callback reads `found` only during the call.
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(each),
            LPARAM(&mut found as *mut Found as isize),
        );
    }
    found.0.map(|(hwnd, _)| hwnd)
}

fn span(seconds: f64) -> TimeSpan {
    TimeSpan {
        Duration: (seconds.max(0.0) * TICKS) as i64,
    }
}

impl MediaControls {
    /// The controls of the app's window, run on its UI thread; none
    /// before the window is shown or where Windows has none.
    pub(crate) fn new(mpv: Arc<Mpv>, emit: Emit) -> Option<MediaControls> {
        let hwnd = app_window()?;
        let interop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().ok()?;
        // SAFETY: a live top-level window of this thread.
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd) }.ok()?;
        controls.SetIsEnabled(true).ok()?;
        let _ = controls.SetIsPlayEnabled(true);
        let _ = controls.SetIsPauseEnabled(true);
        let _ = controls.SetIsStopEnabled(true);
        let _ = controls.SetIsNextEnabled(false);
        let _ = controls.SetIsPreviousEnabled(false);
        let seek_emit = Arc::clone(&emit);
        let pressed = {
            let mpv = Arc::clone(&mpv);
            controls
                .ButtonPressed(&TypedEventHandler::<
                    SystemMediaTransportControls,
                    SystemMediaTransportControlsButtonPressedEventArgs,
                >::new(move |_, args| {
                    let Some(args) = args.as_ref() else {
                        return Ok(());
                    };
                    match args.Button()? {
                        SystemMediaTransportControlsButton::Play => {
                            mpv.set_property("pause", "no");
                        }
                        SystemMediaTransportControlsButton::Pause => {
                            mpv.set_property("pause", "yes");
                        }
                        SystemMediaTransportControlsButton::Stop => {
                            mpv.set_property("pause", "yes");
                            // A split live cannot go back to its start.
                            if !crate::reconnect::split() {
                                mpv.command(&["seek", "0", "absolute"]);
                            }
                        }
                        SystemMediaTransportControlsButton::Next => {
                            emit("button", json!({"button": "next"}));
                        }
                        SystemMediaTransportControlsButton::Previous => {
                            emit("button", json!({"button": "previous"}));
                        }
                        _ => {}
                    }
                    Ok(())
                }))
                .ok()?
        };
        let seek = controls
            .PlaybackPositionChangeRequested(&TypedEventHandler::<
                SystemMediaTransportControls,
                PlaybackPositionChangeRequestedEventArgs,
            >::new(move |_, args| {
                if let Some(args) = args.as_ref() {
                    let at = args.RequestedPlaybackPosition()?.Duration as f64 / TICKS;
                    crate::reconnect::seek(&mpv, &*seek_emit, at.max(0.0));
                }
                Ok(())
            }))
            .unwrap_or(0);
        Some(MediaControls {
            controls,
            tokens: (pressed, seek),
            shown: Mutex::new(Shown::default()),
            rate: Mutex::new(1.0),
        })
    }
}

impl Controls for MediaControls {
    /// Shows `shown`, when it changed.
    fn show(&self, shown: &Shown) {
        let mut last = self.shown.lock().expect("lock poisoned by a panic");
        if *last == *shown {
            return;
        }
        let _ = self.controls.SetIsNextEnabled(shown.next);
        let _ = self.controls.SetIsPreviousEnabled(shown.previous);
        let same = last.same_video(shown);
        *last = shown.clone();
        if same {
            return;
        }
        let update = || -> windows::core::Result<()> {
            let display = self.controls.DisplayUpdater()?;
            display.SetType(MediaPlaybackType::Video)?;
            let video = display.VideoProperties()?;
            video.SetTitle(&HSTRING::from(shown.title.as_str()))?;
            video.SetSubtitle(&HSTRING::from(shown.channel.as_str()))?;
            display.Update()
        };
        if let Err(err) = update() {
            crate::app_debug!("media controls: {err}");
        }
        let controls = self.controls.clone();
        let title = shown.title.clone();
        crate::media_art::fetch(&shown.thumbnail, move |path| {
            let set = || -> windows::core::Result<()> {
                let display = controls.DisplayUpdater()?;
                // A later video's controls keep their own picture.
                if display.VideoProperties()?.Title()?.to_string() != title {
                    return Ok(());
                }
                let path = HSTRING::from(path.as_os_str());
                let file = StorageFile::GetFileFromPathAsync(&path)?.join()?;
                display.SetThumbnail(&RandomAccessStreamReference::CreateFromFile(&file)?)?;
                display.Update()
            };
            if let Err(err) = set() {
                crate::app_debug!("media controls: {err}");
            }
        });
    }

    /// The player's state (REQUIREMENTS.md section 2) as the controls'.
    fn state(&self, state: &str) {
        let status = match state {
            "playing" | "buffering" | "seeking" => MediaPlaybackStatus::Playing,
            "paused" => MediaPlaybackStatus::Paused,
            "ended" | "idle" => MediaPlaybackStatus::Stopped,
            "loading" => MediaPlaybackStatus::Changing,
            _ => MediaPlaybackStatus::Closed,
        };
        let _ = self.controls.SetPlaybackStatus(status);
    }

    /// Where the video is, for the flyout's timeline.
    fn timeline(&self, position: f64, duration: f64, rate: f64) {
        let before = std::mem::replace(
            &mut *self.rate.lock().expect("lock poisoned by a panic"),
            rate,
        );
        if before != rate {
            let _ = self.controls.SetPlaybackRate(rate);
        }
        let update = || -> windows::core::Result<()> {
            let timeline = SystemMediaTransportControlsTimelineProperties::new()?;
            timeline.SetStartTime(span(0.0))?;
            timeline.SetEndTime(span(duration))?;
            timeline.SetMinSeekTime(span(0.0))?;
            timeline.SetMaxSeekTime(span(duration))?;
            timeline.SetPosition(span(position.min(duration.max(0.0))))?;
            self.controls.UpdateTimelineProperties(&timeline)
        };
        if let Err(err) = update() {
            crate::app_debug!("media controls: {err}");
        }
    }
}

impl Drop for MediaControls {
    fn drop(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.tokens.0);
        if self.tokens.1 != 0 {
            let _ = self
                .controls
                .RemovePlaybackPositionChangeRequested(self.tokens.1);
        }
        let _ = self.controls.SetPlaybackStatus(MediaPlaybackStatus::Closed);
        if let Ok(display) = self.controls.DisplayUpdater() {
            let _ = display.ClearAll();
            let _ = display.Update();
        }
        let _ = self.controls.SetIsEnabled(false);
    }
}
