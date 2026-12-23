use leptos::prelude::*;

use crate::links::{AFDIAN_PACK, KOFI_PACK};
use crate::text::{Lang, Text};
use crate::ui::{icon, section_head};

const SHOTS_EN: [&str; 6] = [
    "1-lookup-ja",
    "2-kana",
    "3-lookup-fr",
    "4-study",
    "5-vocab",
    "6-review",
];
const SHOTS_ZH: [&str; 6] = [
    "1-lookup-ja",
    "2-kana",
    "3-lookup-en",
    "4-video-words",
    "5-study",
    "7-review",
];

/// The learning pack: the recorded demo, real screenshots, what the pack
/// adds and costs, and what is free for everyone.
#[component]
pub fn Learning(t: &'static Text, lang: Lang) -> impl IntoView {
    let l = &t.learn;
    let (dir, names) = if lang == Lang::Zh {
        ("zh", &SHOTS_ZH)
    } else {
        ("en", &SHOTS_EN)
    };
    let guide = match lang {
        Lang::En => "/learn/",
        Lang::Zh => "/learn/zh/",
        Lang::Es => "/learn/es/",
        Lang::Fr => "/learn/fr/",
        Lang::De => "/learn/de/",
        Lang::It => "/learn/it/",
    };
    // Alipay and WeChat Pay come first where people have them, the card elsewhere.
    let buy = if lang == Lang::Zh {
        [(AFDIAN_PACK, l.buy), (KOFI_PACK, l.buy_card)]
    } else {
        [(KOFI_PACK, l.buy_card), (AFDIAN_PACK, l.buy)]
    };
    view! {
        <section id="learn" class="section alt">
            <div class="wrap">
                {section_head(t.nav[0], l.title, Some(l.lead))}
                <figure class="learn-demo reveal">
                    <video class="shot" controls playsinline preload="none" poster=format!("screenshots/learning/demo-{dir}.jpg") width="1440" height="900">
                        <source src=format!("screenshots/learning/demo-{dir}.mp4") type="video/mp4"/>
                    </video>
                    <figcaption class="caption-2">{l.demo_note}</figcaption>
                </figure>
                <figure class="learn-shots reveal">
                    {names.iter().zip(l.shots_alt.iter()).map(|(name, alt)| view! {
                        <img class="shot" loading="lazy" src=format!("screenshots/learning/{dir}/{name}.jpg") alt=*alt width="1280" height="960"/>
                    }).collect_view()}
                    <figcaption class="caption-2">{l.shots_note}</figcaption>
                </figure>
                <div class="learn-grid reveal">
                    <div class="card learn-pack">
                        <h3 class="title-1">{l.pack_title}</h3>
                        <ul class="ticks body-6">
                            {l.pack.iter().map(|x| view! { <li>{icon("check", 16)}<span>{*x}</span></li> }).collect_view()}
                        </ul>
                        <div class="learn-offer">
                            <p class="body-6">{l.trial}</p>
                            <p class="body-6"><strong>{l.price}</strong></p>
                            <div class="learn-buy">
                                <a class="btn primary" href=buy[0].0 rel="noopener">{buy[0].1}</a>
                                <a class="btn" href=buy[1].0 rel="noopener">{buy[1].1}</a>
                                <a class="btn" href=guide>{l.guide}</a>
                            </div>
                            <p class="caption-2 muted">{l.fine}</p>
                        </div>
                    </div>
                    <div class="card">
                        <h3 class="title-1">{l.free_title}</h3>
                        <ul class="ticks body-6">
                            {l.free.iter().map(|x| view! { <li>{icon("check", 16)}<span>{*x}</span></li> }).collect_view()}
                        </ul>
                    </div>
                </div>
            </div>
        </section>
    }
}
