//! Retained parent, deferred dialog drive, and Core terminal owner for Windows.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use tao::platform::windows::WindowExtWindows as _;
use tao::window::Window;

use crate::{WebviewId, WvError};

/// A live managed W2 window retained on its UI thread. Only W2 can construct it.
/// Core's registry identity still decides whether an admitted operation is live.
#[derive(Debug)]
pub struct WindowsDialogParent {
    window: Rc<Window>,
}

impl WindowsDialogParent {
    pub(super) fn new(window: Rc<Window>) -> Self {
        Self { window }
    }

    /// Borrow the real native handle while this same-thread lease is retained.
    #[must_use]
    pub fn hwnd(&self) -> isize {
        self.window.hwnd()
    }
}

/// Resolve only the current managed view, releasing its map borrow on return.
pub type WindowsDialogParentResolver<'a> = dyn FnMut(WebviewId) -> Option<WindowsDialogParent> + 'a;

/// Core's existing custody owner, driven after native event handlers return.
/// The atomic is the existing command bridge's terminal intent, not a new policy.
pub type WindowsDialogDriver<'a> =
    dyn FnMut(&mut WindowsDialogParentResolver<'_>, Arc<AtomicBool>) -> Result<(), WvError> + 'a;

/// Borrow Core's existing terminal fence and deferred dialog owner for one run.
///
/// The fence runs synchronously before the first terminal native Close. It must
/// only fence the existing Core/Runtime owners and queue their existing commands;
/// it must not enter a native API or pump the UI loop. A failed fence retains the
/// native run for the Host's fatal disposition, including when no view exists.
pub struct WindowsAppMainOwner<'owner, 'dialog> {
    pub(super) before_stop: Option<&'owner mut dyn FnMut() -> Result<(), WvError>>,
    pub(super) dialog: Option<&'owner mut WindowsDialogDriver<'dialog>>,
}

impl std::fmt::Debug for WindowsAppMainOwner<'_, '_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WindowsAppMainOwner")
            .field("before_stop", &self.before_stop.is_some())
            .field("dialog", &self.dialog.is_some())
            .finish()
    }
}

impl<'owner, 'dialog> WindowsAppMainOwner<'owner, 'dialog> {
    /// Bind the actual Core transition fence and its existing dialog driver.
    #[must_use]
    pub fn new(
        before_stop: &'owner mut dyn FnMut() -> Result<(), WvError>,
        dialog: &'owner mut WindowsDialogDriver<'dialog>,
    ) -> Self {
        Self {
            before_stop: Some(before_stop),
            dialog: Some(dialog),
        }
    }
}
