//! Collects the garbage of every page when the user goes to another application.
//!
//! The timer that should do this can stop for good after a collection that saw the
//! heap grow, and an idle page then keeps all that it released:
//! <https://bugs.webkit.org/show_bug.cgi?id=164472>. `WebKit` has no public call.
//! A system without the private one keeps the garbage and nothing else changes.
//!
//! Tao reports only the focus of each window. On macOS 26.7.3 `isActive` was still
//! true in one of three such reports, so Keld observes the application itself.

use std::ptr::NonNull;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2_app_kit::NSApplicationDidResignActiveNotification;
use objc2_foundation::{MainThreadMarker, NSNotification, NSNotificationCenter, NSObjectProtocol};
use tao::event_loop::EventLoopProxy;
use wry::WebViewExtMacOS as _;

use super::WkUserEvent;

/// Reports to the event loop that another application became active, until dropped.
pub(super) struct ApplicationLeftObserver {
    token: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    _main_thread: MainThreadMarker,
}

impl ApplicationLeftObserver {
    #[allow(unsafe_code, reason = "one public notification registration")]
    pub(super) fn new(main_thread: MainThreadMarker, proxy: EventLoopProxy<WkUserEvent>) -> Self {
        let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
            // A loop that has ended has no page left to collect.
            let _ = proxy.send_event(WkUserEvent::ApplicationLeft);
        });
        // SAFETY: AppKit posts this public notification on the main thread, and the
        // center copies the block, which owns all that it captures.
        let token = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidResignActiveNotification),
                None,
                None,
                &block,
            )
        };
        Self {
            token,
            _main_thread: main_thread,
        }
    }
}

impl Drop for ApplicationLeftObserver {
    #[allow(unsafe_code, reason = "removal of the owned registration")]
    fn drop(&mut self) {
        let token: &AnyObject = (*self.token).as_ref();
        // SAFETY: the token that this center returned, removed on the same thread.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(token) };
    }
}

/// Ask `WebKit` for one collection in the page process of each view, and return how
/// many pools got the message. `WebKit` reports no result of the collection itself.
#[allow(unsafe_code, reason = "two public getters of a live view")]
pub(super) fn collect_garbage<'a>(webviews: impl Iterator<Item = &'a wry::WebView>) -> usize {
    let mut asked = 0;
    for webview in webviews {
        // SAFETY: a live WKWebView on the AppKit thread. Both getters are public
        // and return a non-null object. Each view has a process pool of its own.
        let pool: Retained<NSObject> = unsafe {
            let configuration = webview.webview().configuration();
            msg_send![&*configuration, processPool]
        };
        asked += usize::from(request_collection(&pool));
    }
    asked
}

/// Whether the object knows the private call; without it nothing is sent.
#[allow(unsafe_code, reason = "one private call behind its selector check")]
fn request_collection(pool: &NSObject) -> bool {
    let known = pool.respondsToSelector(objc2::sel!(_garbageCollectJavaScriptObjectsForTesting));
    if known {
        // SAFETY: the pool answers this selector, which takes no argument, returns
        // nothing and only queues a message for the page process.
        unsafe {
            let () = msg_send![pool, _garbageCollectJavaScriptObjectsForTesting];
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_without_the_private_call_gets_no_message() {
        // An unknown selector would raise an Objective-C exception and abort.
        assert!(!request_collection(&NSObject::new()));
    }
}
