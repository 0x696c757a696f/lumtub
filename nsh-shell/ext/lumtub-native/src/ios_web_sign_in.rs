//! Google's sign-in to YouTube in a page of Lumtub's own on iOS, as the Flutter
//! app's `WebSignInController` (ios/Runner/AppDelegate.swift) and Android's
//! `WebSignInActivity` do, for the cookies members-only videos need: no other
//! app's cookies can be read, and NSH has no cookie API. A sheet with a
//! Cancel button holds a web view on a non-persistent data store, which
//! shows only https pages. Once YouTube shows the account signed in, its
//! youtube.com cookies go to a file only this app can read (the core takes
//! them and wipes it), and the page's data is removed.
//!
//! WebKit and UIKit are messaged by name, as `apple_media.rs` does, on the
//! main thread.

use std::cell::RefCell;
use std::collections::HashSet;

use block2::{Block, RcBlock};
use dispatch2::DispatchQueue;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSString;
use tokio::sync::oneshot;

const SIGN_IN: &str = "https://accounts.google.com/ServiceLogin?service=youtube&passive=true\
    &continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue\
    %26next%3Dhttps%253A%252F%252Fm.youtube.com%252F";
/// `UIBarButtonSystemItemCancel`.
const CANCEL: isize = 1;
/// `WKNavigationActionPolicy`: cancel and allow.
const CANCEL_LOAD: isize = 0;
const ALLOW_LOAD: isize = 1;

thread_local! {
    /// The page while it is open: the web view, the button and the sheet
    /// hold it only weakly.
    static OPEN: RefCell<Option<Retained<SignInPage>>> = const { RefCell::new(None) };
}

struct Parts {
    web: Retained<AnyObject>,
    /// The sheet's navigation controller and the controller in it.
    sheet: Retained<AnyObject>,
    root: Retained<AnyObject>,
    /// Answers the call; none once the page is closed.
    answer: RefCell<Option<oneshot::Sender<Option<String>>>>,
}

define_class!(
    /// The web view's navigation delegate, the Cancel button's target and
    /// the sheet's presentation delegate.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumtubWebSignIn"]
    #[ivars = Parts]
    struct SignInPage;

    impl SignInPage {
        #[unsafe(method(cancel:))]
        fn cancel(&self, _sender: Option<&AnyObject>) {
            self.finish(None);
        }

        #[unsafe(method(presentationControllerDidDismiss:))]
        fn dismissed(&self, _controller: &AnyObject) {
            self.finish(None);
        }

        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(
            &self,
            _web: &AnyObject,
            action: &AnyObject,
            handler: &Block<dyn Fn(isize)>,
        ) {
            handler.call((if allowed(action) { ALLOW_LOAD } else { CANCEL_LOAD },));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, web: &AnyObject, _navigation: &AnyObject) {
            let Some(host) = host_of(web) else {
                return;
            };
            let title = NSString::from_str(&host);
            // SAFETY: UIKit's title, on the main thread.
            let _: () = unsafe { msg_send![&*self.ivars().root, setTitle: &*title] };
            if !host_in(&host, "youtube.com") {
                return;
            }
            let this = self.retain();
            let take = RcBlock::new(move |cookies: *mut AnyObject| {
                // SAFETY: WebKit passes an `NSArray` of `NSHTTPCookie`.
                if let Some(cookies) = unsafe { cookies.as_ref() } {
                    this.take(cookies);
                }
            });
            // SAFETY: WebKit's cookie store of the page's own data store; the
            // handler runs on the main thread.
            unsafe {
                let configuration: Retained<AnyObject> = msg_send![web, configuration];
                let store: Retained<AnyObject> = msg_send![&*configuration, websiteDataStore];
                let cookies: Retained<AnyObject> = msg_send![&*store, httpCookieStore];
                let _: () = msg_send![&*cookies, getAllCookies: &*take];
            }
        }
    }
);

impl SignInPage {
    /// Keeps the youtube.com cookies once the account is signed in.
    fn take(&self, cookies: &AnyObject) {
        if self.ivars().answer.borrow().is_none() {
            return;
        }
        // SAFETY: `NSArray` and `NSHTTPCookie` accessors.
        let count: usize = unsafe { msg_send![cookies, count] };
        let mut seen = HashSet::new();
        let mut pairs = Vec::new();
        for index in 0..count {
            // SAFETY: as above; the index is in range.
            let (name, value, domain) = unsafe {
                let cookie: Retained<AnyObject> = msg_send![cookies, objectAtIndex: index];
                let name: Retained<NSString> = msg_send![&*cookie, name];
                let value: Retained<NSString> = msg_send![&*cookie, value];
                let domain: Retained<NSString> = msg_send![&*cookie, domain];
                (name.to_string(), value.to_string(), domain.to_string())
            };
            if host_in(domain.trim_matches('.'), "youtube.com") && seen.insert(name.clone()) {
                pairs.push(format!("{name}={value}"));
            }
        }
        if !seen.contains("SAPISID") && !seen.contains("__Secure-3PAPISID") {
            return;
        }
        let Some(file) = write(pairs.join("; ").as_bytes()) else {
            return;
        };
        self.finish(Some(file));
    }

    /// Whether the sheet is over the app.
    fn shown(&self) -> bool {
        // SAFETY: UIKit's accessor, on the main thread.
        let presenter: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*self.ivars().sheet, presentingViewController] };
        presenter.is_some()
    }

    /// Answers once, closes the page and drops everything it held.
    fn finish(&self, file: Option<String>) {
        let Some(answer) = self.ivars().answer.borrow_mut().take() else {
            return;
        };
        let parts = self.ivars();
        // SAFETY: UIKit and WebKit, on the main thread.
        unsafe {
            let _: () = msg_send![&*parts.web, stopLoading];
            let _: () = msg_send![&*parts.web, setNavigationDelegate: None::<&AnyObject>];
            if let (Some(store), Some(kinds), Some(date)) = (
                data_store(&parts.web),
                class(c"WKWebsiteDataStore"),
                class(c"NSDate"),
            ) {
                let types: Retained<AnyObject> = msg_send![kinds, allWebsiteDataTypes];
                let since: Retained<AnyObject> = msg_send![date, distantPast];
                let done = RcBlock::new(|| {});
                let _: () = msg_send![
                    &*store,
                    removeDataOfTypes: &*types,
                    modifiedSince: &*since,
                    completionHandler: &*done
                ];
            }
            if self.shown() {
                let _: () = msg_send![
                    &*parts.sheet,
                    dismissViewControllerAnimated: Bool::YES,
                    completion: None::<&Block<dyn Fn()>>
                ];
            }
        }
        // The caller may be a method of the page that was the last to hold it.
        let _page = OPEN.with_borrow_mut(Option::take);
        let _ = answer.send(file);
    }
}

fn class(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    AnyClass::get(name)
}

fn data_store(web: &AnyObject) -> Option<Retained<AnyObject>> {
    // SAFETY: WebKit's accessors, on the main thread.
    unsafe {
        let configuration: Retained<AnyObject> = msg_send![web, configuration];
        msg_send![&*configuration, websiteDataStore]
    }
}

/// Whether [host] is [name] or a subdomain of it.
fn host_in(host: &str, name: &str) -> bool {
    host.eq_ignore_ascii_case(name)
        || host.len().checked_sub(name.len() + 1).is_some_and(|at| {
            host.as_bytes()[at] == b'.' && host[at + 1..].eq_ignore_ascii_case(name)
        })
}

/// The host of the page a web view shows.
fn host_of(web: &AnyObject) -> Option<String> {
    // SAFETY: WebKit's and Foundation's accessors.
    unsafe {
        let url: Option<Retained<AnyObject>> = msg_send![web, URL];
        let host: Option<Retained<NSString>> = msg_send![&*url?, host];
        host.map(|host| host.to_string())
    }
}

/// Whether a navigation may go on: every page of the sign-in is https,
/// whatever its host, as in the Flutter app. Google sends it through its
/// domain of the country (accounts.google.it), and a work or school account
/// through the organisation's own sign-in. Only the page's own navigations
/// are held to it, as on Android.
fn allowed(action: &AnyObject) -> bool {
    // SAFETY: WebKit's and Foundation's accessors.
    let (scheme, main) = unsafe {
        let request: Retained<AnyObject> = msg_send![action, request];
        let url: Option<Retained<AnyObject>> = msg_send![&*request, URL];
        let Some(url) = url else {
            return false;
        };
        let scheme: Option<Retained<NSString>> = msg_send![&*url, scheme];
        let frame: Option<Retained<AnyObject>> = msg_send![action, targetFrame];
        let main = match frame {
            Some(frame) => {
                let main: Bool = msg_send![&*frame, isMainFrame];
                main.as_bool()
            }
            None => true,
        };
        (scheme.map(|s| s.to_string().to_lowercase()), main)
    };
    !main || matches!(scheme.as_deref(), Some("https" | "about"))
}

/// Writes the cookies, which the core wipes after reading, where stale ones
/// a crash left are wiped when the app starts; the file's path.
fn write(cookies: &[u8]) -> Option<String> {
    let dir = crate::ytdlp::app_root()?.join("cache").join("temp");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join("web-sign-in.cookies.txt");
    lumtub_platform::vault::write_private(&file, cookies)
        .map_err(|err| crate::app_warn!("The sign-in's cookies were not kept: {err}"))
        .ok()?;
    Some(file.to_string_lossy().into_owned())
}

fn alloc(class: &AnyClass) -> Allocated<AnyObject> {
    // SAFETY: `+alloc` of a class that is not abstract.
    unsafe { msg_send![class, alloc] }
}

/// Whether the app was started to see that the page opens
/// (ci/ios-start.sh), which asks Google for nothing.
pub(crate) fn checking() -> bool {
    std::env::var_os("LUMTUB_NSH_CHECK_SIGN_IN").is_some()
}

/// The app's window: the key one, else the first shown. NSH's own search
/// (`presenting_controller`) knows its window only while the engine runs a
/// module's function.
fn window() -> Option<Retained<AnyObject>> {
    // SAFETY: UIKit's accessors, on the main thread; the elements of the
    // arrays are kept by them while they are read.
    unsafe {
        let app: Retained<AnyObject> = msg_send![class(c"UIApplication")?, sharedApplication];
        let scenes: Retained<AnyObject> = msg_send![&*app, connectedScenes];
        let scenes: Retained<AnyObject> = msg_send![&*scenes, allObjects];
        let kind = class(c"UIWindowScene")?;
        let mut shown = None;
        let count: usize = msg_send![&*scenes, count];
        for at in 0..count {
            let scene: Retained<AnyObject> = msg_send![&*scenes, objectAtIndex: at];
            let windowed: Bool = msg_send![&*scene, isKindOfClass: kind];
            if !windowed.as_bool() {
                continue;
            }
            let windows: Retained<AnyObject> = msg_send![&*scene, windows];
            let count: usize = msg_send![&*windows, count];
            for at in 0..count {
                let window: Retained<AnyObject> = msg_send![&*windows, objectAtIndex: at];
                let root: Option<Retained<AnyObject>> = msg_send![&*window, rootViewController];
                let hidden: Bool = msg_send![&*window, isHidden];
                if root.is_none() || hidden.as_bool() {
                    continue;
                }
                let key: Bool = msg_send![&*window, isKeyWindow];
                if key.as_bool() {
                    return Some(window);
                }
                shown.get_or_insert(window);
            }
        }
        shown
    }
}

/// The controller on top of the app's window, over which the page is shown.
fn top_controller() -> Option<Retained<AnyObject>> {
    let window = window()?;
    // SAFETY: UIKit's accessors, on the main thread.
    unsafe {
        let mut top: Retained<AnyObject> = msg_send![&*window, rootViewController];
        loop {
            let next: Option<Retained<AnyObject>> = msg_send![&*top, presentedViewController];
            let Some(next) = next else {
                return Some(top);
            };
            let leaving: Bool = msg_send![&*next, isBeingDismissed];
            if leaving.as_bool() {
                return Some(top);
            }
            top = next;
        }
    }
}

/// The page, made and shown over the app's top controller; none when
/// something it needs is missing.
fn build(mtm: MainThreadMarker, answer: oneshot::Sender<Option<String>>) -> Option<()> {
    let Some(top) = top_controller() else {
        crate::app_warn!("The sign-in page found no window to open over");
        return None;
    };
    let configuration_class = class(c"WKWebViewConfiguration")?;
    let store = class(c"WKWebsiteDataStore")?;
    let web = class(c"WKWebView")?;
    let controller = class(c"UIViewController")?;
    let navigation = class(c"UINavigationController")?;
    let button = class(c"UIBarButtonItem")?;
    let device = class(c"UIDevice")?;
    let color = class(c"UIColor")?;
    // SAFETY: WebKit's and UIKit's documented API, on the main thread.
    let page = unsafe {
        let configuration: Retained<AnyObject> = msg_send![alloc(configuration_class), init];
        let data: Retained<AnyObject> = msg_send![store, nonPersistentDataStore];
        let _: () = msg_send![&*configuration, setWebsiteDataStore: &*data];
        // Google turns away pages that call themselves an app's web view;
        // this one is only the sign-in, as in Safari.
        let current: Retained<AnyObject> = msg_send![device, currentDevice];
        let version: Retained<NSString> = msg_send![&*current, systemVersion];
        let version = version.to_string();
        let major = version.split('.').next().unwrap_or("18");
        let name = NSString::from_str(&format!("Version/{major}.0 Mobile/15E148 Safari/604.1"));
        let _: () = msg_send![&*configuration, setApplicationNameForUserAgent: &*name];
        let view: Retained<AnyObject> = msg_send![
            alloc(web),
            initWithFrame: CGRect::ZERO,
            configuration: &*configuration
        ];
        let background: Retained<AnyObject> = msg_send![color, systemBackgroundColor];
        let _: () = msg_send![&*view, setOpaque: Bool::NO];
        let _: () = msg_send![&*view, setBackgroundColor: &*background];
        let root: Retained<AnyObject> = msg_send![alloc(controller), init];
        let _: () = msg_send![&*root, setView: &*view];
        let sheet: Retained<AnyObject> =
            msg_send![alloc(navigation), initWithRootViewController: &*root];
        let page = SignInPage::alloc(mtm).set_ivars(Parts {
            web: view,
            sheet,
            root,
            answer: RefCell::new(Some(answer)),
        });
        let page: Retained<SignInPage> = msg_send![super(page), init];
        let parts = page.ivars();
        let cancel: Retained<AnyObject> = msg_send![
            alloc(button),
            initWithBarButtonSystemItem: CANCEL,
            target: &*page,
            action: sel!(cancel:)
        ];
        let item: Retained<AnyObject> = msg_send![&*parts.root, navigationItem];
        let _: () = msg_send![&*item, setLeftBarButtonItem: &*cancel];
        let _: () = msg_send![&*parts.web, setNavigationDelegate: &*page];
        let presentation: Option<Retained<AnyObject>> =
            msg_send![&*parts.sheet, presentationController];
        if let Some(presentation) = presentation {
            let _: () = msg_send![&*presentation, setDelegate: &*page];
        }
        page
    };
    let address = NSString::from_str(if checking() { "about:blank" } else { SIGN_IN });
    let shown = RcBlock::new(|| crate::app_info!("The sign-in page is open"));
    // SAFETY: as above.
    unsafe {
        let url: Option<Retained<AnyObject>> =
            msg_send![class(c"NSURL")?, URLWithString: &*address];
        let request: Retained<AnyObject> =
            msg_send![class(c"NSURLRequest")?, requestWithURL: &*url?];
        let _: Option<Retained<AnyObject>> = msg_send![&*page.ivars().web, loadRequest: &*request];
        let _: () = msg_send![
            &*top,
            presentViewController: &*page.ivars().sheet,
            animated: Bool::YES,
            completion: &*shown
        ];
    }
    OPEN.with_borrow_mut(|open| *open = Some(page));
    Some(())
}

/// Opens the page; [answer] is told the cookies' file, or none when the
/// page was closed first. When the page is open already it answers this
/// call, and the older one ends as closed.
fn present(answer: oneshot::Sender<Option<String>>) {
    let Some(mtm) = MainThreadMarker::new() else {
        crate::app_warn!("ZZ not the main thread");
        return;
    };
    // SAFETY: diagnostics.
    unsafe {
        let app: Retained<AnyObject> = msg_send![class(c"UIApplication").unwrap(), sharedApplication];
        let state: isize = msg_send![&*app, applicationState];
        let scenes: Retained<AnyObject> = msg_send![&*app, connectedScenes];
        let text: Retained<NSString> = msg_send![&*scenes, description];
        crate::app_warn!("ZZ asked; state {state}, scenes {text}");
        crate::app_warn!("ZZ webkit {}", crate::apple_botguard::webkit());
        crate::app_warn!("ZZ nsh finds {:?}", nsh_platform_ios::presenting_controller(mtm).is_some());
        if let Some(window) = window() {
            let inner: Option<Retained<AnyObject>> = msg_send![&*window, window];
            let key: Bool = msg_send![&*window, isKeyWindow];
            crate::app_warn!("ZZ window key {} window.window {}", key.as_bool(), inner.is_some());
        } else {
            crate::app_warn!("ZZ no window");
        }
        if let Some(top) = top_controller() {
            crate::app_warn!("ZZ top {}", top.class().name().to_string_lossy());
        }
    }
    if let Some(open) = OPEN.with_borrow(Clone::clone) {
        if open.shown() {
            if let Some(older) = open.ivars().answer.replace(Some(answer)) {
                let _ = older.send(None);
            }
            return;
        }
        // UIKit never showed it, so nothing could close it either.
        open.finish(None);
    }
    if !crate::apple_botguard::webkit() {
        crate::app_warn!("The sign-in page could not open: WebKit did not load");
    } else if build(mtm, answer).is_none() {
        crate::app_warn!("The sign-in page could not open");
    }
}

/// Opens Google's sign-in page over the app, from any thread: a sign-in runs
/// on the core's, where NSH's `run_on_main_thread` has no engine to ask. The
/// path of the file the youtube.com cookies are in once YouTube shows the
/// account signed in, none when the page was closed before.
pub(crate) async fn web_sign_in() -> Option<String> {
    let (answer, file) = oneshot::channel();
    DispatchQueue::main().exec_async(move || present(answer));
    file.await.ok().flatten()
}
