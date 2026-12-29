use std::time::Duration;

use leptos::prelude::*;

use crate::links::{LAST_FLUTTER, RELEASES};
use crate::text::{ALTSTORE_SOURCE, Text};
use crate::ui::{Ctx, PLATFORMS, icon, section_head};

/// The packages of one system at a time, with how to install them next to
/// them. It opens on the visitor's own system.
#[component]
pub fn Download(t: &'static Text, ctx: Ctx) -> impl IntoView {
    let copied = RwSignal::new(false);
    let copy = move |_| {
        if let Some(window) = web_sys::window() {
            let _ = window.navigator().clipboard().write_text(ALTSTORE_SOURCE);
            copied.set(true);
            set_timeout(move || copied.set(false), Duration::from_millis(1600));
        }
    };
    let panel = move || {
        let chosen = ctx.platform.get();
        let (platform, _) = PLATFORMS[chosen];
        let (_, note) = t.install_notes[chosen];
        let rows = t
            .packages
            .iter()
            .filter(|p| p.platform == platform)
            .map(|p| {
                let href: Box<dyn Fn() -> String + Send + Sync> =
                    if p.suffix == "altstore-source.json" {
                        Box::new(|| ALTSTORE_SOURCE.to_string())
                    } else {
                        Box::new(ctx.link(p.suffix))
                    };
                view! {
                    <a class="row" href=href>
                        <span class="pkg title-3">{p.label}</span>
                        <span class="for body-6 muted">{p.note}</span>
                        <span class="arrow">{icon("download-simple", 18)}</span>
                    </a>
                }
            })
            .collect_view();
        let source = (platform == "iOS").then(|| {
            view! {
                <div class="source">
                    <h4 class="caption-1">{t.altstore_label}</h4>
                    <div class="copy-row">
                        <code class="caption-2">{ALTSTORE_SOURCE}</code>
                        <button class="btn small" on:click=copy>
                            {move || if copied.get() { icon("check", 16).into_any() } else { icon("export", 16).into_any() }}
                            <span aria-live="polite">{move || if copied.get() { t.copied } else { t.copy }}</span>
                        </button>
                    </div>
                </div>
            }
        });
        view! {
            <div class="table">{rows}</div>
            <div class="install">
                {note.split('\n').map(|line| view! { <p class="body-6 muted">{line.to_string()}</p> }).collect_view()}
                {source}
            </div>
        }
    };
    view! {
        <section id="download" class="section">
            <div class="wrap">
                {section_head(t.platforms_title, Some(t.platforms_body))}
                <div class="picker">
                    <div class="tabs" role="group" aria-label=t.platforms_title>
                        {PLATFORMS.iter().zip(t.install_notes).enumerate().map(|(i, ((_, mark), (name, _)))| view! {
                            <button
                                class="tab caption-1"
                                class:on=move || ctx.platform.get() == i
                                aria-pressed=move || (ctx.platform.get() == i).to_string()
                                on:click=move |_| ctx.platform.set(i)
                            >
                                {icon(mark, 18)}
                                <span>{name}</span>
                            </button>
                        }).collect_view()}
                    </div>
                    {panel}
                </div>
                <p class="after"><a class="text-link" href=RELEASES>{t.all_releases}{icon("arrow-right", 16)}</a></p>
                <p class="generations body-6 muted">
                    {t.generations}" "
                    <a class="text-link" href=LAST_FLUTTER>"Lumtub 0.2.96"{icon("arrow-right", 16)}</a>
                </p>
            </div>
        </section>
    }
}
