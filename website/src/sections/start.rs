use leptos::prelude::*;

use crate::text::{Lang, Text};
use crate::ui::icon;

/// One sentence across the page, lit word by word as it scrolls in.
#[component]
pub fn Tagline(lang: Lang) -> impl IntoView {
    let words = lang.tagline_words();
    let gap = if lang.cjk() { "" } else { " " };
    let count = words.len();
    view! {
        <section class="tagline">
            <div class="wrap">
                <p class="heading-2 tagline-text" class:cjk=lang.cjk()>
                    {words.into_iter().enumerate().map(|(i, word)| view! {
                        <span class="word">{word}</span>
                        {(i + 1 < count).then_some(gap)}
                    }).collect_view()}
                </p>
            </div>
        </section>
    }
}

/// The three steps from download to watching.
#[component]
pub fn Steps(t: &'static Text) -> impl IntoView {
    let icons = ["download-simple", "export", "sparkle"];
    view! {
        <section class="section">
            <div class="wrap">
                <header class="section-head reveal">
                    <h2 class="heading-3">{t.steps_title}</h2>
                </header>
                <ol class="steps reveal">
                    {t.steps.iter().zip(icons).enumerate().map(|(i, ((title, body), mark))| view! {
                        <li class="step">
                            <div class="step-top">
                                <span class="step-n caption-3">{i + 1}</span>
                                <span class="step-icon">{icon(mark, 24)}</span>
                            </div>
                            <h3 class="title-1">{*title}</h3>
                            <p class="body-6 muted">{*body}</p>
                        </li>
                    }).collect_view()}
                </ol>
            </div>
        </section>
    }
}

/// Everything else the app does, as a grid of cards.
#[component]
pub fn Features(t: &'static Text) -> impl IntoView {
    view! {
        <section class="section alt">
            <div class="wrap">
                <header class="section-head reveal">
                    <h2 class="heading-3">{t.features_title}</h2>
                </header>
                <div class="grid reveal">
                    {t.features.iter().map(|f| view! {
                        <div class="card">
                            <span class="card-icon">{icon(f.icon, 22)}</span>
                            <h3 class="title-2">{f.title}</h3>
                            <p class="body-6 muted">{f.body}</p>
                        </div>
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}
