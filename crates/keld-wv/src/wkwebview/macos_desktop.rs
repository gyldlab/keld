//! Tells the UI loop that the macOS appearance or the display layout changed.
//!
//! The observer carries no value. The loop takes a fresh sample, so the change
//! payload is never trusted. Both callbacks run on the main thread.
//! Apple: <https://developer.apple.com/documentation/appkit/nsapplication/didchangescreenparametersnotification>
//! Apple: <https://developer.apple.com/documentation/appkit/nsapplication/effectiveappearance>

#![deny(unsafe_op_in_unsafe_fn)]

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DeclaredClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_foundation::{NSObject, NSString};
use tao::event_loop::EventLoopProxy;

use super::WkUserEvent;

const APPEARANCE_KEY: &str = "effectiveAppearance";
const SCREENS_CHANGED: &str = "NSApplicationDidChangeScreenParametersNotification";

define_class!(
    // SAFETY: NSObject has no subclass invariants beyond object initialization.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = EventLoopProxy<WkUserEvent>]
    struct KeldDesktopObserver;

    impl KeldDesktopObserver {
        // SAFETY: a notification selector returns void and takes the notification.
        #[unsafe(method(screensDidChange:))]
        fn screens_did_change(&self, _notification: *mut AnyObject) {
            self.wake();
        }

        // SAFETY: this is the exact NSKeyValueObserving callback signature. Only
        // the appearance key is observed, and no argument is read.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn value_did_change(
            &self,
            _key: *mut AnyObject,
            _object: *mut AnyObject,
            _change: *mut AnyObject,
            _context: *mut std::ffi::c_void,
        ) {
            self.wake();
        }
    }
);

impl KeldDesktopObserver {
    fn wake(&self) {
        // A closed loop has no reader left, so a failed send has no effect.
        let _ = self.ivars().send_event(WkUserEvent::DesktopChanged);
    }
}

/// Registration for one event-loop session. Drop removes both observers.
pub(super) struct DesktopChanges {
    observer: Retained<KeldDesktopObserver>,
    application: Retained<AnyObject>,
}

impl DesktopChanges {
    #[allow(
        unsafe_code,
        reason = "one observer on two documented AppKit change sources"
    )]
    pub(super) fn observe(
        main_thread: MainThreadMarker,
        proxy: EventLoopProxy<WkUserEvent>,
    ) -> Self {
        let observer = main_thread.alloc::<KeldDesktopObserver>().set_ivars(proxy);
        // SAFETY: the object is freshly allocated with its ivars set. Every call has
        // the exact documented signature and runs on the main thread. Neither source
        // retains the observer; Drop removes it before its last reference goes away.
        unsafe {
            let observer: Retained<KeldDesktopObserver> = msg_send![super(observer), init];
            let application: Retained<AnyObject> =
                msg_send![class!(NSApplication), sharedApplication];
            let center: Retained<AnyObject> =
                msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                &*center,
                addObserver: &*observer,
                selector: sel!(screensDidChange:),
                name: &*NSString::from_str(SCREENS_CHANGED),
                object: &*application
            ];
            let _: () = msg_send![
                &*application,
                addObserver: &*observer,
                forKeyPath: &*NSString::from_str(APPEARANCE_KEY),
                options: 0_usize,
                context: std::ptr::null_mut::<std::ffi::c_void>()
            ];
            Self {
                observer,
                application,
            }
        }
    }
}

impl Drop for DesktopChanges {
    #[allow(unsafe_code, reason = "removes the two registrations made above")]
    fn drop(&mut self) {
        // SAFETY: both registrations were made by `observe` with this live observer,
        // and this main-thread-only value drops on the same thread.
        unsafe {
            let center: Retained<AnyObject> =
                msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![&*center, removeObserver: &*self.observer];
            let _: () = msg_send![
                &*self.application,
                removeObserver: &*self.observer,
                forKeyPath: &*NSString::from_str(APPEARANCE_KEY)
            ];
        }
    }
}
