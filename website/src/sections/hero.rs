use leptos::prelude::*;

use crate::release::Os;
use crate::text::{Lang, Text};
use crate::ui::{Ctx, PLATFORMS, dims, icon, primary_button, shot};

/// The top of the page: what Lumtub is, the download for the visitor's
/// system, and the app itself on a stage in the default skin's colours.
#[component]
pub fn Hero(t: &'static Text, ctx: Ctx, lang: Lang) -> impl IntoView {
    let intel = (ctx.os == Os::Mac).then(|| {
        view! { <a class="text-link" href=ctx.link("macos-x64.dmg")>{t.mac_intel}</a> }
    });
    let version = move || {
        ctx.release
            .get()
            .map(|r| format!("{} {}", t.latest, r.version))
    };
    let (width, height) = dims("app/hero.jpg");
    view! {
        <section class="hero" id="top">
            <div class="wrap hero-inner">
                <h1 class="heading-1">
                    <span>{t.hero_title[0]}</span>
                    " "
                    <br/>
                    <span class="mark">{t.hero_title[1]}</span>
                </h1>
                <p class="lead body-lead">{t.hero_body}</p>
                <div class="cta">
                    {primary_button(t, ctx)}
                    <a class="btn large" href="#learn">{t.hero_learn}</a>
                </div>
                <p class="cta-sub caption-2">
                    <span>{version}</span>
                    {intel}
                    <a class="text-link" href="#download">{t.other_systems}</a>
                </p>
                {(ctx.os == Os::Ios).then(|| view! { <p class="note caption-2">{t.ios_note}</p> })}
                <ul class="systems" aria-label=t.platforms_title>
                    {PLATFORMS.iter().zip(t.install_notes).enumerate().map(|(i, ((_, mark), (name, _)))| view! {
                        <li>
                            <a class="system caption-1" href="#download" on:click=move |_| ctx.platform.set(i)>
                                {icon(mark, 18)}
                                <span>{name}</span>
                            </a>
                        </li>
                    }).collect_view()}
                </ul>
            </div>
            <div class="wrap">
                <div class="stage reveal">
                    <img src=shot(lang, "app/hero.jpg") alt=t.highlights[0].alt width=width height=height fetchpriority="high"/>
                </div>
                <ul class="proof">
                    {t.proof.iter().map(|p| view! { <li class="caption-1">{icon("check", 16)}{*p}</li> }).collect_view()}
                </ul>
            </div>
        </section>
    }
}
