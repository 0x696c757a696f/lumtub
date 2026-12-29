//! The hidden page Google's BotGuard runs in for a PO token on iOS and
//! macOS, as the Flutter app's `BotGuardPage` (ios/Runner/AppDelegate.swift).
//! It is blank and loads nothing: `po_token.rs` makes every request, so none
//! passes by Lumtub's proxy and TLS rules. Made only when a token is needed
//! and closed right after, so it holds no memory while videos play.
//!
//! WebKit is messaged by name, as `apple_media.rs` does, on the main thread.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use block2::{Block, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSString};

/// How long a script may take before the call fails.
const LIMIT: Duration = Duration::from_secs(25);
/// `WKNavigationActionPolicy`: cancel and allow.
const CANCEL: isize = 0;
const ALLOW: isize = 1;
/// Blocks every load the page could start itself (fetch, XHR, WebSocket,
/// pictures).
const OFFLINE: &str = r#"[{"trigger":{"url-filter":"://"},"action":{"type":"block"}}]"#;

type Answer = Result<String, String>;

struct Page {
    view: Retained<AnyObject>,
    /// The view holds its navigation delegate only weakly.
    _guard: Retained<Guard>,
    /// The blank page has loaded, and [`OFFLINE`] is in place: a script
    /// waits for both, as the load would wipe it.
    loaded: bool,
    guarded: bool,
    waiting: Option<(String, Sender<Answer>)>,
}

thread_local! {
    static OPEN: RefCell<Option<Page>> = const { RefCell::new(None) };
}

define_class!(
    /// The page's navigation delegate.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumtubBotGuard"]
    struct Guard;

    impl Guard {
        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, view: &AnyObject, _navigation: &AnyObject) {
            go(view, |page| page.loaded = true);
        }

        /// A script cannot move the page to a site or hand a link to the
        /// system.
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(&self, _view: &AnyObject, action: &AnyObject, handler: &Block<dyn Fn(isize)>) {
            // SAFETY: WebKit's and Foundation's accessors.
            let address: Option<Retained<NSString>> = unsafe {
                let request: Retained<AnyObject> = msg_send![action, request];
                let url: Option<Retained<AnyObject>> = msg_send![&*request, URL];
                url.and_then(|url| msg_send![&*url, absoluteString])
            };
            let blank = address.is_none_or(|address| address.to_string() == "about:blank");
            handler.call((if blank { ALLOW } else { CANCEL },));
        }

        /// The system ended the page's process: what waits fails.
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn ended(&self, _view: &AnyObject) {
            shut();
        }
    }
);

/// Runs the async function body [script] in the page and answers the string
/// it returns; blocks, so never on the main thread.
pub(crate) fn run(script: String) -> Answer {
    let (answer, told) = channel();
    DispatchQueue::main().exec_async(move || start(script, answer));
    told.recv_timeout(LIMIT).unwrap_or_else(|why| {
        Err(match why {
            RecvTimeoutError::Timeout => "The BotGuard page did not answer in 25 s",
            RecvTimeoutError::Disconnected => "The BotGuard page was closed",
        }
        .to_owned())
    })
}

/// Drops the page; what waits for it fails.
pub(crate) fn close() {
    DispatchQueue::main().exec_async(shut);
}

fn shut() {
    let Some(page) = OPEN.with_borrow_mut(Option::take) else {
        return;
    };
    // SAFETY: WebKit's API on the main thread.
    unsafe {
        let () = msg_send![&*page.view, stopLoading];
        let () = msg_send![&*page.view, setNavigationDelegate: None::<&AnyObject>];
    }
}

fn start(script: String, answer: Sender<Answer>) {
    let Some(view) = OPEN
        .with_borrow(|open| open.as_ref().map(|page| page.view.clone()))
        .or_else(open)
    else {
        let _ = answer.send(Err("This device has no web view".to_owned()));
        return;
    };
    go(&view, |page| page.waiting = Some((script, answer)));
}

/// Makes the page and starts loading it.
fn open() -> Option<Retained<AnyObject>> {
    let mtm = MainThreadMarker::new()?;
    if !webkit() {
        return None;
    }
    let configuration = AnyClass::get(c"WKWebViewConfiguration")?;
    let store = AnyClass::get(c"WKWebsiteDataStore")?;
    let web = AnyClass::get(c"WKWebView")?;
    let rules = AnyClass::get(c"WKContentRuleListStore")?;
    let size = CGSize {
        width: 1.0,
        height: 1.0,
    };
    // SAFETY: WebKit's documented API on the main thread.
    let (view, guard, rules) = unsafe {
        let made: Allocated<AnyObject> = msg_send![configuration, alloc];
        let made: Retained<AnyObject> = msg_send![made, init];
        let data: Retained<AnyObject> = msg_send![store, nonPersistentDataStore];
        let () = msg_send![&*made, setWebsiteDataStore: &*data];
        let view: Allocated<AnyObject> = msg_send![web, alloc];
        let view: Retained<AnyObject> = msg_send![
            view,
            initWithFrame: CGRect { origin: CGPoint::ZERO, size },
            configuration: &*made
        ];
        let guard: Retained<Guard> = msg_send![Guard::alloc(mtm), init];
        let () = msg_send![&*view, setNavigationDelegate: &*guard];
        let rules: Option<Retained<AnyObject>> = msg_send![rules, defaultStore];
        (view, guard, rules)
    };
    OPEN.set(Some(Page {
        view: view.clone(),
        _guard: guard,
        loaded: false,
        guarded: rules.is_none(),
        waiting: None,
    }));
    let guarded = view.clone();
    let compiled = RcBlock::new(move |list: *mut AnyObject, _error: *mut AnyObject| {
        // SAFETY: WebKit passes a `WKContentRuleList` or nothing, on the main
        // thread.
        unsafe {
            if let Some(list) = list.as_ref() {
                let made: Retained<AnyObject> = msg_send![&*guarded, configuration];
                let content: Retained<AnyObject> = msg_send![&*made, userContentController];
                let () = msg_send![&*content, addContentRuleList: list];
            }
        }
        go(&guarded, |page| page.guarded = true);
    });
    // SAFETY: as above.
    unsafe {
        if let Some(rules) = rules {
            let () = msg_send![
                &*rules,
                compileContentRuleListForIdentifier: &*NSString::from_str("lumtub-botguard-offline"),
                encodedContentRuleList: &*NSString::from_str(OFFLINE),
                completionHandler: &*compiled
            ];
        }
        let html = NSString::from_str("<!doctype html><title>BotGuard</title>");
        let _: Option<Retained<AnyObject>> =
            msg_send![&*view, loadHTMLString: &*html, baseURL: None::<&AnyObject>];
    }
    Some(view)
}

/// Makes [change] to the open page while it is [view], and runs the script
/// that waits once the page is ready for it.
fn go(view: &AnyObject, change: impl FnOnce(&mut Page)) {
    let ready = OPEN.with_borrow_mut(|open| {
        let page = open
            .as_mut()
            .filter(|page| std::ptr::eq(&raw const *page.view, view))?;
        change(page);
        if page.loaded && page.guarded {
            page.waiting.take()
        } else {
            None
        }
    });
    if let Some((script, answer)) = ready {
        evaluate(view, &script, answer);
    }
}

fn evaluate(view: &AnyObject, script: &str, answer: Sender<Answer>) {
    let Some(world) = AnyClass::get(c"WKContentWorld") else {
        let _ = answer.send(Err("This system's web view is too old".to_owned()));
        return;
    };
    let done = RcBlock::new(move |value: *mut AnyObject, error: *mut AnyObject| {
        // SAFETY: WebKit passes the function's value or an `NSError`.
        let said = unsafe {
            if let Some(error) = error.as_ref() {
                let why: Retained<NSString> = msg_send![error, localizedDescription];
                Err(why.to_string())
            } else {
                let text = value.as_ref().and_then(AnyObject::downcast_ref::<NSString>);
                Ok(text.map(ToString::to_string).unwrap_or_default())
            }
        };
        let _ = answer.send(said);
    });
    // SAFETY: WebKit's documented API (iOS 14, macOS 11) on the main thread.
    unsafe {
        let world: Retained<AnyObject> = msg_send![world, pageWorld];
        let () = msg_send![
            view,
            callAsyncJavaScript: &*NSString::from_str(script),
            arguments: &*NSDictionary::<NSString, AnyObject>::new(),
            inFrame: None::<&AnyObject>,
            inContentWorld: &*world,
            completionHandler: &*done
        ];
    }
}

/// Loads WebKit on first use; false when it is missing.
pub(crate) fn webkit() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        // SAFETY: loads a system framework; the handle is never closed.
        !unsafe {
            libc::dlopen(
                c"/System/Library/Frameworks/WebKit.framework/WebKit".as_ptr(),
                libc::RTLD_LAZY,
            )
        }
        .is_null()
    })
}
