use leptos::ev::Event;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::links::{PRIVACY, REPO, WEBLATE};
use crate::motion;
use crate::release::Release;
use crate::sections::{
    Download, Faq, Features, Final, Hero, Highlights, Learning, Privacy, Steps, Support, Tagline,
};
use crate::skins::SkinState;
use crate::text::Lang;
use crate::ui::{Ctx, icon, storage};

/// The ids of the sections the menu links to, in the order of `Text::nav`.
const SECTIONS: [&str; 6] = ["learn", "features", "download", "privacy", "faq", "support"];

/// The language asked for in the address, else the one chosen before, else
/// the browser's, else English.
fn initial_lang() -> Lang {
    let window = web_sys::window();
    let from_query = window
        .as_ref()
        .and_then(|w| w.location().search().ok())
        .and_then(|s| web_sys::UrlSearchParams::new_with_str(&s).ok())
        .and_then(|p| p.get("lang"));
    let saved = storage().and_then(|s| s.get_item("lang").ok().flatten());
    let browser = window.and_then(|w| w.navigator().language());
    [from_query, saved, browser]
        .into_iter()
        .flatten()
        .find_map(|code| Lang::from_code(&code))
        .unwrap_or(Lang::En)
}

/// The whole page: the menu, the sections and the footer.
#[component]
pub fn App() -> impl IntoView {
    let lang = RwSignal::new(initial_lang());
    let menu = RwSignal::new(false);
    let active = RwSignal::new(String::new());
    let ctx = Ctx::new();
    let skin = SkinState::new();

    spawn_local(async move {
        if let Some(release) = Release::fetch().await {
            ctx.release.set(Some(release));
        }
    });

    Effect::new(move |_| {
        let l = lang.get();
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.set_title(l.text().title);
            if let Some(root) = doc.document_element() {
                let _ = root.set_attribute("lang", l.code());
            }
        }
        request_animation_frame(move || motion::observe(active));
    });

    Effect::new(move |_| {
        let open = menu.get();
        if let Some(body) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.body())
        {
            let _ = body.class_list().toggle_with_force("menu-open", open);
        }
    });

    let pick_lang = move |ev: Event| {
        let Some(next) = Lang::from_code(&event_target_value(&ev)) else {
            return;
        };
        if let Some(s) = storage() {
            let _ = s.set_item("lang", next.code());
        }
        menu.set(false);
        // A fresh load in the new language, so nothing on the page (or a
        // browser's own page translation) is left over from the old one.
        if let Some(w) = web_sys::window() {
            let loc = w.location();
            let hash = loc.hash().unwrap_or_default();
            let path = loc.pathname().unwrap_or_default();
            if loc
                .replace(&format!("{path}?lang={}{hash}", next.code()))
                .is_ok()
            {
                return;
            }
        }
        lang.set(next);
    };

    move || {
        let l = lang.get();
        let t = l.text();
        let links = move |mobile: bool| {
            SECTIONS
                .iter()
                .zip(t.nav)
                .enumerate()
                .map(|(i, (id, label))| {
                    view! {
                        <a
                            href=format!("#{id}")
                            class:current=move || active.get() == *id
                            style=move || mobile.then(|| format!("--i:{i}"))
                            on:click=move |_| menu.set(false)
                        >
                            {label}
                        </a>
                    }
                })
                .collect_view()
        };
        view! {
            <a class="skip" href="#main">{t.skip}</a>
            <header class="nav-wrap">
                <nav class="nav" aria-label="Lumtub">
                    <a class="brand" href="#top" on:click=move |_| menu.set(false)>
                        <img src="icon.png" alt="" width="24" height="24"/>
                        <span>"Lumtub"</span>
                    </a>
                    <div class="nav-links">{links(false)}</div>
                    <div class="nav-actions">
                        <label class="ghost lang">
                            {icon("translate", 16)}
                            <span>{t.lang_name}</span>
                            <select aria-label="Language" on:change=pick_lang>
                                {Lang::ALL.into_iter().map(|o| view! {
                                    <option value=o.code() selected=o == l>{o.text().lang_name}</option>
                                }).collect_view()}
                            </select>
                        </label>
                        <a class="ghost square" href=REPO aria-label="GitHub">{icon("github-logo", 20)}</a>
                        <a class="btn primary small nav-cta" href="#download">{t.nav_download}</a>
                        <button
                            class="burger"
                            class:open=move || menu.get()
                            aria-label=t.menu
                            aria-expanded=move || menu.get().to_string()
                            on:click=move |_| menu.update(|m| *m = !*m)
                        >
                            <span></span>
                            <span></span>
                        </button>
                    </div>
                </nav>
            </header>
            <div class="menu-panel" class:open=move || menu.get() aria-hidden=move || (!menu.get()).to_string()>
                <div class="menu-links">{links(true)}</div>
            </div>
            <main id="main">
                <Hero t=t ctx=ctx lang=l/>
                <Learning t=t lang=l/>
                <Highlights t=t lang=l skin=skin/>
                <Tagline lang=l/>
                <Steps t=t/>
                <Features t=t/>
                <Download t=t ctx=ctx/>
                <Privacy t=t/>
                <Faq t=t/>
                <Final t=t ctx=ctx/>
                <Support t=t lang=l/>
            </main>
            <footer class="footer">
                <div class="wrap footer-inner">
                    <a class="brand" href="#top">
                        <img src="icon.png" alt="" width="20" height="20"/>
                        <span>"Lumtub"</span>
                    </a>
                    <p class="caption-2 footer-links">
                        <a href=REPO>{t.footer_links[0]}</a>
                        <a href=format!("{REPO}/issues")>{t.footer_links[1]}</a>
                        <a href=WEBLATE>{t.footer_links[2]}</a>
                        <a href=PRIVACY>{t.footer_links[3]}</a>
                    </p>
                    <p class="caption-2 footer-note">{t.footer}</p>
                </div>
            </footer>
        }
    }
}
