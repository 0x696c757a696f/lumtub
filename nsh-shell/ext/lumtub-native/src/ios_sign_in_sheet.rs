//! A sign-in's page over the app on iOS, as the Flutter app's
//! `ASWebAuthenticationSession` (ios/Runner/AppDelegate.swift `signInPage`):
//! the service sends the page back to a server Lumtub runs on 127.0.0.1.
//! Safari would send Lumtub to the background, where iOS suspends it and
//! the server cannot answer; this sheet keeps Lumtub in front.
//!
//! AuthenticationServices is messaged by name, as `ios_web_sign_in.rs`
//! does WebKit, on the main thread.

use std::cell::RefCell;
use std::sync::LazyLock;

use block2::RcBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::NSString;
use objc2_ui_kit::UIView;
use tokio::sync::{oneshot, watch};

/// Whether a sign-in waits for its page.
static WAITING: LazyLock<watch::Sender<bool>> = LazyLock::new(|| watch::Sender::new(false));

thread_local! {
    /// The session while its sheet is open, with the window it asks for.
    static OPEN: RefCell<Option<(Retained<AnyObject>, Retained<Anchor>)>> =
        const { RefCell::new(None) };
}

/// A sign-in that waits for its page; the sheet closes when it is dropped.
pub(crate) struct SignInHold;

impl SignInHold {
    pub(crate) fn new() -> SignInHold {
        WAITING.send_replace(true);
        SignInHold
    }
}

impl Drop for SignInHold {
    fn drop(&mut self) {
        WAITING.send_replace(false);
    }
}

define_class!(
    /// The session's presentation context provider.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LumtubSignInAnchor"]
    #[ivars = Retained<AnyObject>]
    struct Anchor;

    impl Anchor {
        #[unsafe(method_id(presentationAnchorForWebAuthenticationSession:))]
        fn window(&self, _session: &AnyObject) -> Retained<AnyObject> {
            self.ivars().clone()
        }
    }
);

/// Shows [url] in the sheet; told when it closes, none when it cannot.
fn present(url: &str) -> Option<oneshot::Receiver<()>> {
    let mtm = MainThreadMarker::new()?;
    // SAFETY: loads a system framework; the handle is never closed.
    let loaded = unsafe {
        libc::dlopen(
            c"/System/Library/Frameworks/AuthenticationServices.framework/AuthenticationServices"
                .as_ptr(),
            libc::RTLD_LAZY,
        )
    };
    if loaded.is_null() {
        return None;
    }
    let session_class = AnyClass::get(c"ASWebAuthenticationSession")?;
    let view: Retained<UIView> = nsh_platform_ios::presenting_controller(mtm)?.view()?;
    let (closed, wait) = oneshot::channel();
    let closed = RefCell::new(Some(closed));
    let done = RcBlock::new(move |_back: *mut AnyObject, _error: *mut AnyObject| {
        if let Some(closed) = closed.take() {
            let _ = closed.send(());
        }
    });
    // SAFETY: AuthenticationServices' and UIKit's documented API, on the
    // main thread; the session copies the block and holds its provider
    // weakly, so `OPEN` keeps both.
    let (session, anchor, started) = unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![&*view, window];
        let anchor = Anchor::alloc(mtm).set_ivars(window?);
        let anchor: Retained<Anchor> = msg_send![super(anchor), init];
        let address: Option<Retained<AnyObject>> =
            msg_send![AnyClass::get(c"NSURL")?, URLWithString: &*NSString::from_str(url)];
        let session: Allocated<AnyObject> = msg_send![session_class, alloc];
        let session: Retained<AnyObject> = msg_send![
            session,
            initWithURL: &*address?,
            callbackURLScheme: &*NSString::from_str("lumtub"),
            completionHandler: &*done
        ];
        let _: () = msg_send![&*session, setPresentationContextProvider: &*anchor];
        let started: Bool = msg_send![&*session, start];
        (session, anchor, started.as_bool())
    };
    close();
    if !started {
        return None;
    }
    OPEN.with_borrow_mut(|open| *open = Some((session, anchor)));
    Some(wait)
}

/// Takes the sheet away.
fn close() {
    if let Some((session, _)) = OPEN.with_borrow_mut(Option::take) {
        // SAFETY: AuthenticationServices, on the main thread.
        let _: () = unsafe { msg_send![&*session, cancel] };
    }
}

/// Opens [url] over the app until the sign-in it is for ends or the user
/// closes it; false when it did not open.
pub(crate) async fn open(url: String) -> bool {
    let mut waiting = WAITING.subscribe();
    let shown = nsh_core::element::run_on_main_thread(move || present(&url)).await;
    let Ok(Some(closed)) = shown else {
        return false;
    };
    tokio::select! {
        _ = closed => {}
        _ = waiting.wait_for(|waiting| !waiting) => {}
    }
    let _ = nsh_core::element::run_on_main_thread(close).await;
    true
}
