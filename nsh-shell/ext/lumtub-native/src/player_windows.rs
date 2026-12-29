//! The player's picture on Windows: libmpv draws into a swap chain made
//! for composition (`d3d11-output-mode=composition`, its
//! `display-swapchain`), which the component shows as its composition
//! visual. NSH stacks it in order with what it draws, so the player's
//! controls and anything else drawn after the view (menus, dialogs) lie
//! over the picture, as in the Flutter app, where a child window would
//! cover them. The swap chain is sized to the view in pixels
//! (`d3d11-composition-size`). The system's media controls are SMTC
//! (`smtc.rs`).
//!
//! The visuals and the swap chain the component holds go with the view;
//! libmpv and its video output end on a thread of their own (`player.rs`),
//! so closing a video never holds the window up.

use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};

use nsh_core::JsonValue;
use nsh_platform_windows::windows::Win32::Graphics::Direct3D11::ID3D11Device;
use nsh_platform_windows::windows::Win32::Graphics::DirectComposition::{
    IDCompositionDesktopDevice, IDCompositionRectangleClip, IDCompositionVisual2,
    IDCompositionVisual3,
};
use nsh_platform_windows::windows::Win32::Graphics::Dxgi::IDXGISwapChain1;
use nsh_platform_windows::windows::core::{IUnknown, Interface};
use nsh_platform_windows::{ComponentContext, Components, NativeComponent, Placement};

use crate::player::{self, Controls, Emit, Moment, Running, Shown};
use crate::smtc::MediaControls;

/// The swap chain's size before the view is placed: mpv needs one to
/// start its video output.
const FIRST_SIZE: (i32, i32) = (64, 36);

/// Registers `lumtub.player` on [components].
pub(crate) fn register(components: &Components) {
    crate::screen_hdr::prime();
    components.register(
        "lumtub.player",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            Box::new(Player::new(context))
        }),
    );
}

/// A swap chain mpv made, handed from the event thread to the UI thread:
/// the address of an `IUnknown` reference this side owns (0: none waiting).
#[derive(Default)]
struct Handoff(AtomicUsize);

impl Handoff {
    /// Keeps a reference to the swap chain at `address` (mpv's
    /// `display-swapchain`) for the UI thread, dropping one not taken yet.
    fn offer(&self, address: usize) {
        if address == 0 {
            return;
        }
        let raw = address as *mut std::ffi::c_void;
        // SAFETY: mpv's live swap chain, an IUnknown; borrowed for the
        // AddRef that makes the reference kept here.
        let Some(owned) = (unsafe { IUnknown::from_raw_borrowed(&raw) }).cloned() else {
            return;
        };
        let old = self.0.swap(owned.into_raw() as usize, Ordering::AcqRel);
        Self::release(old);
    }

    /// The swap chain offered last, if one is waiting.
    fn take(&self) -> Option<IDXGISwapChain1> {
        let address = self.0.swap(0, Ordering::AcqRel);
        if address == 0 {
            return None;
        }
        // SAFETY: the reference `offer` made, owned from here on.
        let unknown = unsafe { IUnknown::from_raw(address as *mut std::ffi::c_void) };
        unknown.cast::<IDXGISwapChain1>().ok()
    }

    fn release(address: usize) {
        if address != 0 {
            // SAFETY: a reference `offer` made and nobody took.
            drop(unsafe { IUnknown::from_raw(address as *mut std::ffi::c_void) });
        }
    }
}

impl Drop for Handoff {
    fn drop(&mut self) {
        Self::release(*self.0.get_mut());
    }
}

/// The visuals the picture shows in: `outer` clips to what the view's
/// ancestors leave visible, `inner` holds the swap chain, placed and
/// clipped to the view's rounded corners.
struct Visuals {
    outer: IDCompositionVisual2,
    inner: IDCompositionVisual2,
    corners: IDCompositionRectangleClip,
}

/// The size mpv draws at: the view's, small while the window is minimised
/// or in the tray. The interface sets the view's, the event thread looks
/// whether the window can be seen.
#[derive(Default)]
struct DrawnSize(Mutex<Sizes>);

#[derive(Default)]
struct Sizes {
    view: (i32, i32),
    /// The size last asked of mpv.
    asked: (i32, i32),
}

impl DrawnSize {
    /// Has mpv draw at the size that fits now, for a new size of the view
    /// or none.
    fn follow(&self, mpv: &crate::mpv::Mpv, view: Option<(i32, i32)>) {
        let mut sizes = self.0.lock().expect("lock poisoned by a panic");
        sizes.view = view.unwrap_or(sizes.view);
        if sizes.view.0 < 1 {
            return;
        }
        let size = crate::rendering::drawn_size(sizes.view, crate::quit_guard::out_of_sight());
        if size == sizes.asked {
            return;
        }
        sizes.asked = size;
        mpv.set_property("d3d11-composition-size", &format!("{}x{}", size.0, size.1));
    }
}

struct Player {
    emit: Emit,
    running: Option<Running>,
    handoff: Arc<Handoff>,
    visuals: Option<Visuals>,
    swap: Option<IDXGISwapChain1>,
    drawn: Arc<DrawnSize>,
    placed: Option<Placement>,
    shown: Shown,
    /// Whether the swap chain is asked for HDR.
    hdr: bool,
}

impl Player {
    fn new(context: ComponentContext) -> Player {
        let emit: Emit = {
            let context = context.clone();
            Arc::new(move |name: &str, data: JsonValue| context.emit(name, data))
        };
        let handoff = Arc::new(Handoff::default());
        let drawn = Arc::new(DrawnSize::default());
        let told = {
            let (handoff, drawn) = (Arc::clone(&handoff), Arc::clone(&drawn));
            let last = AtomicUsize::new(0);
            Box::new(move |mpv: &crate::mpv::Mpv, moment: Moment| {
                if !matches!(moment, Moment::Reconfigured) {
                    drawn.follow(mpv, None);
                    return;
                }
                let address = mpv.int64("display-swapchain").unwrap_or(0) as usize;
                if address != 0 && last.swap(address, Ordering::Relaxed) != address {
                    handoff.offer(address);
                    context.redraw();
                }
            })
        };
        let video = [
            ("vo", "gpu-next".to_owned()),
            ("gpu-api", "d3d11".to_owned()),
            ("gpu-context", "d3d11".to_owned()),
            ("d3d11-output-mode", "composition".to_owned()),
            (
                "d3d11-composition-size",
                format!("{}x{}", FIRST_SIZE.0, FIRST_SIZE.1),
            ),
        ];
        let running = player::start(&video, Arc::clone(&emit), told);
        Player {
            emit,
            running,
            handoff,
            visuals: None,
            swap: None,
            drawn,
            placed: None,
            shown: Shown::default(),
            hdr: false,
        }
    }

    /// On an HDR screen mpv sets the swap chain's colour space to the
    /// video's (10-bit PQ for an HDR one), which Windows composes as HDR; it
    /// cannot ask a composition swap chain's screen itself, so it is told.
    /// Without HDR it draws in standard range and maps HDR down.
    fn follow_screen(&mut self) {
        crate::screen_hdr::note_window();
        let hdr = lumtub_player::dynamic_range::shows_hdr(crate::screen_hdr::screen().headroom);
        if hdr == self.hdr {
            return;
        }
        self.hdr = hdr;
        if let Some(running) = &self.running {
            running
                .mpv
                .set_property("target-colorspace-hint", if hdr { "yes" } else { "auto" });
        }
    }

    fn play(&mut self, source: Option<u64>) {
        self.follow_screen();
        match &self.running {
            Some(running) => running.play(source),
            None => player::missing(&self.emit),
        }
    }

    /// The media controls, made once the window shows; what they show.
    fn media(&mut self) {
        let Some(running) = &self.running else { return };
        let mut media = running.media.lock().expect("lock poisoned by a panic");
        if media.is_none() {
            *media = MediaControls::new(Arc::clone(&running.mpv), Arc::clone(&self.emit))
                .map(|controls| Arc::new(controls) as Arc<dyn Controls>);
        }
        if let Some(controls) = media.as_ref() {
            controls.show(&self.shown);
        }
    }

    /// Shows the swap chain mpv made last, when there is a new one.
    fn adopt_swap_chain(&mut self) {
        let Some(swap) = self.handoff.take() else {
            return;
        };
        if let Some(visuals) = &self.visuals {
            // SAFETY: plain calls on live visuals, on their thread.
            if let Err(err) = unsafe { visuals.inner.SetContent(&swap) } {
                crate::app_warn!("player: the picture could not be shown: {err}");
            }
        }
        self.swap = Some(swap);
    }

    /// Has mpv make its video output anew once the graphics device it drew
    /// with was removed (a driver update, a GPU reset): it shows nothing
    /// from then on (lib/app/graphics_recovery.dart, which had to start the
    /// app again). The video goes on where it was.
    fn mend_output(&self) {
        let (Some(swap), Some(running)) = (&self.swap, &self.running) else {
            return;
        };
        // SAFETY: plain calls on a live swap chain and its device.
        let removed = unsafe {
            swap.GetDevice::<ID3D11Device>()
                .is_ok_and(|device| device.GetDeviceRemovedReason().is_err())
        };
        if !removed {
            return;
        }
        crate::app_warn!("player: the graphics device was removed; a new video output is made");
        let mpv = Arc::clone(&running.mpv);
        // Each change waits for the output before to end.
        lumtub_net::http::runtime().spawn_blocking(move || {
            mpv.set_property("vo", "null");
            mpv.set_property("vo", "gpu-next");
        });
    }

    /// Puts the picture where the view was drawn: the swap chain scaled
    /// from its buffers to the view while mpv resizes them.
    fn arrange(&self, at: &Placement) {
        let Some(visuals) = &self.visuals else { return };
        let (w, h) = (at.size.0 as f32, at.size.1 as f32);
        let mut matrix = at.matrix;
        if let Some(swap) = &self.swap {
            // SAFETY: a plain call on a live swap chain.
            if let Ok(desc) = unsafe { swap.GetDesc1() }
                && desc.Width > 0
                && desc.Height > 0
            {
                let (sx, sy) = (w / desc.Width as f32, h / desc.Height as f32);
                matrix.M11 *= sx;
                matrix.M12 *= sx;
                matrix.M21 *= sy;
                matrix.M22 *= sy;
            }
        }
        // SAFETY: plain calls on live visuals, on their thread; the window
        // commits after `placed`.
        unsafe {
            let _ = visuals.inner.SetTransform2(&matrix);
            let c = &visuals.corners;
            let _ = c.SetLeft2(0.0);
            let _ = c.SetTop2(0.0);
            let _ = c.SetRight2(w);
            let _ = c.SetBottom2(h);
            let [tl, tr, br, bl] = at.radii;
            let _ = c.SetTopLeftRadiusX2(tl);
            let _ = c.SetTopLeftRadiusY2(tl);
            let _ = c.SetTopRightRadiusX2(tr);
            let _ = c.SetTopRightRadiusY2(tr);
            let _ = c.SetBottomRightRadiusX2(br);
            let _ = c.SetBottomRightRadiusY2(br);
            let _ = c.SetBottomLeftRadiusX2(bl);
            let _ = c.SetBottomLeftRadiusY2(bl);
            let _ = visuals.outer.SetClip2(&at.clip);
            if let Ok(v) = visuals.outer.cast::<IDCompositionVisual3>() {
                let _ = v.SetOpacity2(at.alpha.clamp(0.0, 1.0));
            }
        }
    }
}

impl NativeComponent for Player {
    fn composed(&self) -> bool {
        true
    }

    fn visual(&mut self, device: &IDCompositionDesktopDevice) -> Option<IDCompositionVisual2> {
        // SAFETY: plain calls on the window's live composition device.
        let made = unsafe {
            (|| -> nsh_platform_windows::windows::core::Result<Visuals> {
                let outer = device.CreateVisual()?;
                let inner = device.CreateVisual()?;
                let corners = device.CreateRectangleClip()?;
                inner.SetClip(&corners)?;
                outer.AddVisual(&inner, true, None)?;
                Ok(Visuals {
                    outer,
                    inner,
                    corners,
                })
            })()
        };
        let visuals = match made {
            Ok(visuals) => visuals,
            Err(err) => {
                crate::app_warn!("player: no visual for the picture: {err}");
                return None;
            }
        };
        // Asked again for another window or a new graphics device.
        self.mend_output();
        if let Some(window) = crate::smtc::app_window() {
            crate::quit_guard::watch(window);
        }
        if let Some(swap) = &self.swap {
            // SAFETY: plain calls on live objects, on the UI thread.
            let _ = unsafe { visuals.inner.SetContent(swap) };
        }
        let outer = visuals.outer.clone();
        self.visuals = Some(visuals);
        if let Some(at) = self.placed {
            self.arrange(&at);
        }
        Some(outer)
    }

    fn placed(&mut self, at: Option<Placement>) {
        self.adopt_swap_chain();
        self.media();
        self.follow_screen();
        self.placed = at;
        if let Some(at) = at {
            if let Some(running) = &self.running {
                self.drawn.follow(&running.mpv, Some(at.size));
            }
            self.arrange(&at);
        }
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        if !self.shown.set(name, value) && name == "source" {
            let source = value
                .and_then(JsonValue::as_f64)
                .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
                .map(|n| n as u64);
            self.play(source);
        }
    }

    fn command(&mut self, name: &str, args: &JsonValue) {
        if let Some(running) = &self.running {
            running.command(name, args);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // This side's references keep the swap chain until they go.
        if let Some(running) = self.running.take() {
            running.stop_aside(crate::memory_trim::release_freed_memory);
        }
        if let Some(visuals) = self.visuals.take() {
            // SAFETY: a plain call on a live visual, on its thread.
            let _ = unsafe { visuals.inner.SetContent(None::<&IUnknown>) };
        }
        self.swap = None;
    }
}
