//! Collects the garbage of a page when it loses the focus of the user.
//!
//! The timer of `WebKit` that should do this can stop for good after a collection that
//! saw the heap grow, and an idle page then keeps all that it released:
//! <https://bugs.webkit.org/show_bug.cgi?id=164472>. `WebKit` has no public call, so a
//! script in the page allocates until the engine collects by itself.

use objc2::MainThreadOnly as _;
use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_web_kit::{
    WKContentWorld, WKUserScript, WKUserScriptInjectionTime, WKWebViewConfiguration,
};

/// Adds the script to the view that this configuration will make.
#[allow(unsafe_code, reason = "one fixed script in the isolated content world")]
pub(super) fn install(configuration: &WKWebViewConfiguration) {
    let main_thread = configuration.mtm();
    let source = NSString::from_str(include_str!("page_collection.js"));
    // SAFETY: public calls on the AppKit main thread, which the main-thread-only
    // configuration proves, before a view exists. The controller retains the script.
    unsafe {
        let script: Retained<WKUserScript> =
            WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                main_thread.alloc::<WKUserScript>(),
                &source,
                WKUserScriptInjectionTime::AtDocumentStart,
                false,
                &WKContentWorld::defaultClientWorld(main_thread),
            );
        configuration.userContentController().addUserScript(&script);
    }
}
