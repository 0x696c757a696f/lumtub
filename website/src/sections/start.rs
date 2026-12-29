use leptos::prelude::*;

use crate::text::Text;
use crate::ui::section_head;

/// The three steps from download to watching.
#[component]
pub fn Steps(t: &'static Text) -> impl IntoView {
    view! {
        <section class="section">
            <div class="wrap">
                {section_head(t.steps_title, None)}
                <ol class="steps">
                    {t.steps.iter().enumerate().map(|(i, (title, body))| view! {
                        <li class="step">
                            <h3 class="title-1"><span class="step-n">{i + 1}</span>{*title}</h3>
                            <p class="body-6 muted">{*body}</p>
                        </li>
                    }).collect_view()}
                </ol>
            </div>
        </section>
    }
}

/// Everything else the app does, as plain columns of text.
#[component]
pub fn Features(t: &'static Text) -> impl IntoView {
    view! {
        <section class="section alt">
            <div class="wrap">
                {section_head(t.features_title, None)}
                <div class="grid">
                    {t.features.iter().map(|f| view! {
                        <div class="feature">
                            <h3 class="title-2">{f.title}</h3>
                            <p class="body-6 muted">{f.body}</p>
                        </div>
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}
