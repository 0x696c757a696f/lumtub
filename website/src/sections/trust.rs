use leptos::prelude::*;

use crate::links::PRIVACY;
use crate::text::Text;
use crate::ui::{icon, section_head};

/// What stays on the device and what leaves it.
#[component]
pub fn Privacy(t: &'static Text) -> impl IntoView {
    view! {
        <section id="privacy" class="section alt">
            <div class="wrap">
                {section_head(t.nav[3], t.privacy_title, Some(t.privacy_body))}
                <div class="two reveal">
                    <div class="card">
                        <h3 class="title-1">{icon("shield-check", 22)}{t.stays_title}</h3>
                        <ul class="ticks body-6">
                            {t.stays.iter().map(|s| view! { <li>{icon("check", 16)}<span>{*s}</span></li> }).collect_view()}
                        </ul>
                    </div>
                    <div class="card">
                        <h3 class="title-1">{icon("arrow-up-right", 22)}{t.leaves_title}</h3>
                        <ul class="ticks out body-6">
                            {t.leaves.iter().map(|s| view! { <li>{icon("arrow-up-right", 16)}<span>{*s}</span></li> }).collect_view()}
                        </ul>
                    </div>
                </div>
                <p class="center after">
                    <a class="text-link" href=PRIVACY>{t.privacy_more}{icon("arrow-right", 16)}</a>
                </p>
            </div>
        </section>
    }
}

/// Questions and answers, each folded until asked.
#[component]
pub fn Faq(t: &'static Text) -> impl IntoView {
    view! {
        <section id="faq" class="section">
            <div class="wrap narrow">
                {section_head(t.nav[4], t.faq_title, None)}
                <div class="faq reveal">
                    {t.faq.iter().map(|(question, answer)| view! {
                        <details>
                            <summary class="title-3">{*question}<span class="chev">{icon("caret-down", 20)}</span></summary>
                            <p class="body-3 muted">{*answer}</p>
                        </details>
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}
