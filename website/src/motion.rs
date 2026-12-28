use std::cell::RefCell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

thread_local! {
    static OBSERVERS: RefCell<Vec<IntersectionObserver>> = const { RefCell::new(Vec::new()) };
}

fn observer(
    margin: &str,
    on: impl Fn(&IntersectionObserverEntry) + 'static,
) -> Option<IntersectionObserver> {
    let callback = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, _: IntersectionObserver| {
            for entry in entries.iter() {
                if let Ok(entry) = entry.dyn_into::<IntersectionObserverEntry>() {
                    on(&entry);
                }
            }
        },
    );
    let init = IntersectionObserverInit::new();
    init.set_root_margin(margin);
    let obs =
        IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &init).ok()?;
    callback.forget();
    Some(obs)
}

fn each(selector: &str, mut f: impl FnMut(web_sys::Element)) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(list) = doc.query_selector_all(selector) else {
        return;
    };
    for i in 0..list.length() {
        if let Some(el) = list
            .item(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        {
            f(el);
        }
    }
}

/// Marks the menu's link of the section in view. Runs again after every full
/// re-render.
pub fn observe(active: RwSignal<String>) {
    OBSERVERS.with(|o| {
        for obs in o.borrow_mut().drain(..) {
            obs.disconnect();
        }
    });
    let Some(sections) = observer("-45% 0px -50% 0px", move |entry| {
        if entry.is_intersecting() {
            active.set(entry.target().id());
        }
    }) else {
        return;
    };
    each("main section[id]", |el| sections.observe(&el));
    OBSERVERS.with(|o| o.borrow_mut().push(sections));
}
