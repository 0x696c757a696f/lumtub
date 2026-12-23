//! The small pieces every section shares: icons, pictures, the section
//! heading, the download button and the state the sections read.

use leptos::prelude::*;

use crate::icons;
use crate::links::RELEASES;
use crate::release::{Os, Release};
use crate::text::{Lang, Text};

/// What the sections share: the newest release once it is known, the
/// visitor's system, and the system chosen in the download section.
#[derive(Clone, Copy)]
pub struct Ctx {
    pub release: RwSignal<Option<Release>>,
    pub os: Os,
    /// An index into [`PLATFORMS`].
    pub platform: RwSignal<usize>,
}

/// The systems of the download section, in the order of `Text::install_notes`,
/// each with the `Package::platform` it lists and its icon.
pub const PLATFORMS: [(&str, &str); 5] = [
    ("Windows", "windows-logo"),
    ("macOS", "apple-logo"),
    ("Linux", "linux-logo"),
    ("Android", "android-logo"),
    ("iOS", "apple-logo"),
];

impl Ctx {
    pub fn new() -> Ctx {
        let os = Os::detect();
        Ctx {
            release: RwSignal::new(None),
            os,
            platform: RwSignal::new(os.index().unwrap_or(0)),
        }
    }

    /// The address of the newest package whose name ends with `suffix`, or
    /// the release page while the release is not known.
    pub fn link(self, suffix: &'static str) -> impl Fn() -> String + Copy {
        move || {
            self.release
                .get()
                .and_then(|r| r.asset(suffix))
                .unwrap_or_else(|| RELEASES.to_string())
        }
    }
}

pub fn icon(name: &'static str, size: u32) -> impl IntoView {
    view! {
        <svg class="icon" viewBox="0 0 256 256" width=size height=size fill="currentColor" aria-hidden="true" inner_html=icons::body(name)></svg>
    }
}

/// The screenshots the build takes (`docs/screenshots/frame.py`): each
/// exists with a Chinese interface too and has the size of its window.
const BUILD_SHOTS: [&str; 3] = ["app/hero.jpg", "app/home.jpg", "app/playing.jpg"];

/// The address of a screenshot, in the page's language where there is one.
pub fn shot(lang: Lang, name: &str) -> String {
    if lang == Lang::Zh && BUILD_SHOTS.contains(&name) {
        format!("screenshots/zh/{name}")
    } else {
        format!("screenshots/{name}")
    }
}

/// A screenshot's size in pixels, so its space is kept before it loads.
/// The pictures taken by hand are larger than the build's.
pub fn dims(name: &str) -> (u32, u32) {
    if BUILD_SHOTS.contains(&name) {
        (1280, 720)
    } else {
        (1600, 1002)
    }
}

/// A section's heading: a small label, the title and an optional line under it.
pub fn section_head(
    eyebrow: &'static str,
    title: &'static str,
    lead: Option<&'static str>,
) -> impl IntoView {
    view! {
        <header class="section-head reveal">
            <p class="eyebrow">{eyebrow}</p>
            <h2 class="heading-3">{title}</h2>
            {lead.map(|lead| view! { <p class="body-3 muted">{lead}</p> })}
        </header>
    }
}

/// The main download button: the package for the visitor's system, or a
/// link to the download section when the system is not known.
pub fn primary_button(t: &'static Text, ctx: Ctx) -> impl IntoView {
    let (label, href): (&'static str, Box<dyn Fn() -> String + Send + Sync>) = match ctx.os.index()
    {
        Some(i) => (t.download_for[i], Box::new(ctx.link(ctx.os.suffix()))),
        None => (t.nav_download, Box::new(|| "#download".to_string())),
    };
    view! {
        <a class="btn primary large" href=href>
            {icon("download-simple", 20)}
            <span>{label}</span>
        </a>
    }
}

pub fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
