//! macOS native Quit admission for the existing renderer-window close owner.
//!
//! Tao 0.37.2 runs the app as `TaoApp`, an `NSApplication` subclass that overrides
//! only `sendEvent:`. The Dock, Command-Q, scripts, logout and shutdown all reach
//! `terminate:`, so Keld overrides that one inherited selector, as Electron does.
//! Returning from it accepts the request and hands it to the app's own Quit owner,
//! which may still refuse; the app then stays, as in Electron.
//! `applicationShouldTerminate:` answers do not fit: "cancel" makes macOS abandon a
//! logout or shutdown, "now" skips that owner, and "later" keeps `AppKit` waiting for
//! a reply, so Tao's normal stop could not end the application.
//! Source: <https://github.com/tauri-apps/tao/blob/tao-v0.37.2/src/platform_impl/macos/app.rs>
//! Electron: <https://github.com/electron/electron/blob/main/shell/browser/mac/electron_application.mm>
//! Apple: <https://developer.apple.com/documentation/objectivec/class_addmethod(_:_:_:_:)>
//! Apple: <https://developer.apple.com/documentation/appkit/nsapplication/terminate(_:)>
//!
//! Verified on Darwin 25.6.0 arm64 by the Host's system Quit test: the Quit reply is
//! "accepted", a window may still refuse, and the app ends through its own Quit.

#![deny(unsafe_op_in_unsafe_fn)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::CStr;
use std::rc::{Rc, Weak};
use std::sync::OnceLock;

use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, class, ffi, msg_send, sel};
use tao::event_loop::EventLoopProxy;
use wry::WebViewExtMacOS;

use super::{View, WkUserEvent};
use crate::error::WvError;

struct Owner {
    application: usize,
    proxy: EventLoopProxy<WkUserEvent>,
    pending: Cell<bool>,
    delivery_failed: Cell<bool>,
}

thread_local! {
    // No process-global native handle or strong sender survives a loop session.
    // The callback upgrades this weak owner only on AppKit's main thread.
    static OWNER: RefCell<Option<Weak<Owner>>> = const { RefCell::new(None) };
}

// Method registration is process lifetime. Session admission is separate.
static HOOK_CLASS: OnceLock<Result<usize, &'static str>> = OnceLock::new();

/// Owns the callback's admission for exactly this main-thread event-loop session.
/// Rc prevents moving this guard to an I/O thread. Drop retires the only strong
/// owner; later callbacks return without dispatch, even if the weak slot remains.
pub(super) struct NativeQuitBridge {
    owner: Rc<Owner>,
    main_thread: MainThreadMarker,
}

fn error(detail: &str) -> WvError {
    WvError::EventLoop(format!("native Quit bridge: {detail}"))
}

impl NativeQuitBridge {
    pub(super) fn bind(
        main_thread: MainThreadMarker,
        proxy: EventLoopProxy<WkUserEvent>,
    ) -> Result<Self, WvError> {
        let (application, class) = native_scope(main_thread)?;
        let registered = HOOK_CLASS.get_or_init(|| install_method(class));
        match registered {
            Ok(registered) if *registered == class => verify_method(class).map_err(error)?,
            Ok(_) => return Err(error("application class changed after native registration")),
            Err(detail) => return Err(error(detail)),
        }
        let owner = Rc::new(Owner {
            application,
            proxy,
            pending: Cell::new(false),
            delivery_failed: Cell::new(false),
        });
        OWNER
            .try_with(|slot| {
                let mut slot = slot
                    .try_borrow_mut()
                    .map_err(|_| error("callback owner is already borrowed"))?;
                if slot.as_ref().and_then(Weak::upgrade).is_some() {
                    return Err(error("another event-loop session owns native Quit"));
                }
                *slot = Some(Rc::downgrade(&owner));
                Ok(())
            })
            .map_err(|_| error("main-thread callback storage is unavailable"))??;
        Ok(Self { owner, main_thread })
    }

    pub(super) fn failure(&self) -> Option<WvError> {
        self.owner
            .delivery_failed
            .get()
            .then(|| error("could not dispatch the native request to its live UI loop"))
    }

    /// Clear the coalescing latch when the UI loop consumes an OS Quit intent.
    pub(super) fn consume_intent(&self) {
        self.owner.pending.set(false);
    }

    /// Ask each renderer window to close, exactly as its close button does. The
    /// existing `CloseRequested` handler still owns release and anchor draining.
    /// Registry windows have a Core close owner and are never closed here.
    pub(super) fn request_renderer_closes(
        &self,
        views: &BTreeMap<u32, View>,
        closing: &[u32],
    ) -> Result<(), WvError> {
        self.consume_intent();
        for (id, view) in views {
            if view.registry_managed || closing.contains(id) {
                continue;
            }
            let window = view
                .webview
                .webview()
                .window()
                .ok_or_else(|| error("a renderer no longer owns its native window"))?;
            request_close(&window, self.main_thread);
        }
        Ok(())
    }
}

#[allow(unsafe_code, reason = "one class lookup of the running NSApplication")]
fn native_scope(_: MainThreadMarker) -> Result<(usize, usize), WvError> {
    // SAFETY: Tao has already constructed NSApplication on this proven main thread
    // for the surrounding EventLoop. Both getters use their exact signatures.
    // `class` names the declared class even while key-value observing has swapped
    // in a hidden subclass, which inherits the override.
    unsafe {
        let application: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if application.is_null() {
            return Err(error("NSApplication is unavailable"));
        }
        let class: *const AnyClass = msg_send![application, class];
        if class.is_null() || CStr::from_ptr(ffi::class_getName(class)) != c"TaoApp" {
            return Err(error("the application is not the qualified Tao class"));
        }
        Ok((application as usize, class as usize))
    }
}

/// `-[NSApplication terminate:]`: returns void and takes one object, the sender.
const TERMINATE_TYPES: &CStr = c"v@:@";

#[allow(
    unsafe_code,
    reason = "typed function pointer to an untyped method pointer"
)]
fn callback_imp() -> Imp {
    // SAFETY: The runtime stores an erased IMP, never called directly here.
    // class_addMethod receives the exact self/_cmd/sender -> void encoding of
    // request_quit, including its C-unwind calling convention.
    unsafe {
        std::mem::transmute::<unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject), Imp>(
            request_quit,
        )
    }
}

#[allow(unsafe_code, reason = "one class_addMethod on the application class")]
fn install_method(class: usize) -> Result<usize, &'static str> {
    // SAFETY: class comes only from native_scope on the main thread. The
    // registered class outlives this process. class_addMethod overrides the
    // inherited NSApplication method and refuses if TaoApp already has its own;
    // no existing method, superclass, ivar or object is changed.
    let added = unsafe {
        ffi::class_addMethod(
            class as *mut AnyClass,
            sel!(terminate:),
            callback_imp(),
            TERMINATE_TYPES.as_ptr(),
        )
    };
    if !added.as_bool() {
        return Err("the native Quit selector already has an owner");
    }
    verify_method(class)?;
    Ok(class)
}

#[allow(unsafe_code, reason = "read back of the method installed above")]
fn verify_method(class: usize) -> Result<(), &'static str> {
    // SAFETY: The exact process-lifetime class was obtained on the UI thread.
    // Runtime method metadata is read only; the erased implementation is compared,
    // never called. The runtime owns its non-null type-encoding C string.
    unsafe {
        let method = ffi::class_getInstanceMethod(class as *const AnyClass, sel!(terminate:));
        if method.is_null() {
            return Err("the native Quit selector disappeared");
        }
        let actual_types = ffi::method_getTypeEncoding(method);
        if actual_types.is_null() || CStr::from_ptr(actual_types) != TERMINATE_TYPES {
            return Err("the native Quit selector encoding changed");
        }
        let implementation = ffi::method_getImplementation(method);
        if implementation.is_none_or(|imp| imp as usize != callback_imp() as usize) {
            return Err("the native Quit selector implementation changed");
        }
    }
    Ok(())
}

#[allow(
    unsafe_code,
    reason = "AppKit calls this with the application as its receiver"
)]
unsafe extern "C-unwind" fn request_quit(application: *mut AnyObject, _: Sel, _: *mut AnyObject) {
    // The opaque receiver is compared only, never dereferenced. No AppKit
    // API is called. Fallible TLS/borrow/weak operations keep the C callback
    // non-panicking and ignore absent or retired owners.
    let owner = OWNER
        .try_with(|slot| {
            slot.try_borrow()
                .ok()
                .and_then(|slot| slot.as_ref().and_then(Weak::upgrade))
        })
        .ok()
        .flatten();
    if let Some(owner) = owner
        && owner.application == application as usize
        && !owner.pending.replace(true)
        && owner
            .proxy
            .send_event(WkUserEvent::NativeQuitRequested)
            .is_err()
    {
        owner.delivery_failed.set(true);
    }
    // No super call: only the existing application Quit owner ends the process.
}

#[allow(unsafe_code, reason = "one performClose: on a live window")]
fn request_close(window: &objc2_app_kit::NSWindow, _: MainThreadMarker) {
    // SAFETY: This retained, currently owned NSWindow is used on the UI thread.
    // performClose: takes a nullable object sender and returns void. Apple's
    // delegate veto remains intact. Tao 0.37.2 window_should_close enqueues a real
    // CloseRequested and returns NO; no recursive Keld callback or direct drop.
    // <https://developer.apple.com/documentation/appkit/nswindow/performclose(_:)>
    // Pinned Tao window_delegate.rs and app_state.rs: emit_event -> queue_event.
    unsafe {
        let _: () = msg_send![window, performClose: std::ptr::null_mut::<AnyObject>()];
    }
}
