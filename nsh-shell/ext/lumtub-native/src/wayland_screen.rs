//! What a Wayland compositor says about the screen the app's window is on
//! (`direct_video_headroom` of the Flutter app's direct_video.cc): whether
//! it takes a PQ BT.2020 picture and how bright the screen gets, through
//! the color-management-v1 protocol. Asked on a queue of its own over
//! GTK's connection, so GTK's events stay GTK's. GTK thread.

use std::ffi::c_void;

use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::WpColorManagementSurfaceFeedbackV1,
    wp_color_manager_v1::{
        self, Feature, Primaries, RenderIntent, TransferFunction, WpColorManagerV1,
    },
    wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
    wp_image_description_v1::{self, WpImageDescriptionV1},
};

/// The most answers waited for before the screen counts as standard range.
const MOST_WAITS: usize = 4;

/// The light a screen gives, in nits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Light {
    /// Its brightest.
    pub(crate) peak: f64,
    /// Standard white.
    pub(crate) white: f64,
}

/// What the compositor answered so far.
#[derive(Default)]
struct Answers {
    parametric: bool,
    pq: bool,
    bt2020: bool,
    perceptual: bool,
    /// The sRGB curve. GTK tags no picture at all where a standard one
    /// cannot be described, and would then clip a PQ one at white.
    srgb: bool,
    described: Option<bool>,
    done: bool,
    most: u32,
    white: u32,
    target: u32,
}

impl Answers {
    fn takes_pq(&self) -> bool {
        self.parametric && self.pq && self.bt2020 && self.perceptual && self.srgb
    }

    fn light(&self) -> Option<Light> {
        let peak = if self.target > 0 {
            self.target
        } else {
            self.most
        };
        (peak > 0 && self.white > 0).then(|| Light {
            peak: f64::from(peak),
            white: f64::from(self.white),
        })
    }
}

/// The light of the screen [surface] is on; none where the compositor
/// takes no PQ BT.2020 surface or does not say.
///
/// # Safety
///
/// [display] and [surface] must be GTK's live `wl_display` and `wl_surface`.
pub(crate) unsafe fn light(display: *mut c_void, surface: *mut c_void) -> Option<Light> {
    // SAFETY: the caller's live display; the backend does not own it.
    let backend = unsafe { Backend::from_foreign_display(display.cast()) };
    let connection = Connection::from_backend(backend);
    // SAFETY: the caller's live surface, on this display.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }.ok()?;
    let surface = WlSurface::from_id(&connection, id).ok()?;
    let (globals, mut queue) = registry_queue_init::<Answers>(&connection).ok()?;
    let handle = queue.handle();
    let manager: WpColorManagerV1 = globals.bind(&handle, 1..=1, ()).ok()?;
    let mut answers = Answers::default();
    queue.roundtrip(&mut answers).ok()?;
    let mut light = None;
    if answers.takes_pq() {
        let feedback = manager.get_surface_feedback(&surface, &handle, ());
        let preferred = feedback.get_preferred(&handle, ());
        for _ in 0..MOST_WAITS {
            if answers.described.is_some() || queue.roundtrip(&mut answers).is_err() {
                break;
            }
        }
        if answers.described == Some(true) {
            preferred.get_information(&handle, ());
            for _ in 0..MOST_WAITS {
                if answers.done || queue.roundtrip(&mut answers).is_err() {
                    break;
                }
            }
            light = answers.light();
        }
        preferred.destroy();
        feedback.destroy();
    }
    manager.destroy();
    // Best effort: what is left unsent goes with GTK's next request.
    let _ = connection.flush();
    light
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Answers {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpColorManagerV1, ()> for Answers {
    fn event(
        answers: &mut Self,
        _: &WpColorManagerV1,
        event: wp_color_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wp_color_manager_v1::Event;
        match event {
            Event::SupportedIntent {
                render_intent: WEnum::Value(RenderIntent::Perceptual),
            } => answers.perceptual = true,
            Event::SupportedFeature {
                feature: WEnum::Value(Feature::Parametric),
            } => answers.parametric = true,
            Event::SupportedTfNamed {
                tf: WEnum::Value(TransferFunction::St2084Pq),
            } => answers.pq = true,
            Event::SupportedTfNamed {
                tf: WEnum::Value(TransferFunction::Srgb),
            } => answers.srgb = true,
            Event::SupportedPrimariesNamed {
                primaries: WEnum::Value(Primaries::Bt2020),
            } => answers.bt2020 = true,
            _ => {}
        }
    }
}

impl Dispatch<WpImageDescriptionV1, ()> for Answers {
    fn event(
        answers: &mut Self,
        _: &WpImageDescriptionV1,
        event: wp_image_description_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_image_description_v1::Event::Failed { .. } => answers.described = Some(false),
            wp_image_description_v1::Event::Ready { .. } => answers.described = Some(true),
            _ => {}
        }
    }
}

impl Dispatch<WpImageDescriptionInfoV1, ()> for Answers {
    fn event(
        answers: &mut Self,
        _: &WpImageDescriptionInfoV1,
        event: wp_image_description_info_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use wp_image_description_info_v1::Event;
        match event {
            Event::Luminances {
                max_lum,
                reference_lum,
                ..
            } => {
                answers.most = max_lum;
                answers.white = reference_lum;
            }
            Event::TargetLuminance { max_lum, .. } => answers.target = max_lum,
            Event::Done => answers.done = true,
            _ => {}
        }
    }
}

delegate_noop!(Answers: ignore WpColorManagementSurfaceFeedbackV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_is_as_bright_as_its_target_says() {
        let mut answers = Answers {
            most: 10000,
            white: 203,
            ..Answers::default()
        };
        assert_eq!(answers.light().map(|l| l.peak), Some(10000.0));
        answers.target = 800;
        assert_eq!(
            answers.light(),
            Some(Light {
                peak: 800.0,
                white: 203.0
            })
        );
        answers.white = 0;
        assert_eq!(answers.light(), None);
    }

    #[test]
    fn a_picture_goes_out_as_pq_only_where_all_of_it_is_taken() {
        let mut answers = Answers {
            parametric: true,
            pq: true,
            bt2020: true,
            perceptual: true,
            ..Answers::default()
        };
        assert!(!answers.takes_pq());
        answers.srgb = true;
        assert!(answers.takes_pq());
    }
}
