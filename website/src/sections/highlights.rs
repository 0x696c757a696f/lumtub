use leptos::prelude::*;

use crate::skins::{SkinPreview, SkinState};
use crate::text::{Lang, Text};
use crate::ui::{dims, section_head, shot};

/// What sets Lumtub apart, one picture each; the last one is the live skin
/// preview instead of a picture.
#[component]
pub fn Highlights(t: &'static Text, lang: Lang, skin: SkinState) -> impl IntoView {
    let last = t.highlights.len() - 1;
    view! {
        <section id="features" class="section">
            <div class="wrap">
                {section_head(t.nav[1], t.why_title, Some(t.why_lead))}
                {t.highlights.iter().enumerate().map(|(i, h)| {
                    let media = if i == last {
                        view! { <SkinPreview t=t lang=lang state=skin/> }.into_any()
                    } else {
                        let (width, height) = dims(lang, h.shot);
                        view! {
                            <img class="shot" loading="lazy" src=shot(lang, h.shot) alt=h.alt width=width height=height/>
                        }.into_any()
                    };
                    view! {
                        <article class="highlight reveal" class:flip=i % 2 == 1 && i != last class:stack=i == last>
                            <div class="hl-text">
                                <span class="index caption-3">{format!("0{}", i + 1)}</span>
                                <h3 class="heading-5">{h.title}</h3>
                                <p class="body-3 muted">{h.body}</p>
                            </div>
                            {media}
                        </article>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}
