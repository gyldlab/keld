//! GH540 compatibility storage for the existing primary application session.
//! Native CONTROL is physical custody only. The Runtime and Window Registry
//! keep the authority to admit the operation that holds it.

mod data;
mod delivery;
pub(super) mod native_control;
pub(in crate::app_session) mod numeric;
mod send;

use super::primary_writer::PrimaryWriter;
use super::renderer_dispatch::RendererOutcomes;
use super::{HostAppError, PrimaryRouterHandle, app_detail};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};

pub(super) struct CompatSession {
    ledger: Mutex<native_control::CompatLedger>,
    writer: PrimaryWriter,
    backing_released: AtomicBool,
    renderer_outcomes: OnceLock<Weak<RendererOutcomes>>,
    capacity_epoch: AtomicU64,
    next_numeric_correlation: AtomicU32,
    capacity_wait: Mutex<()>,
    capacity_changed: Condvar,
}

impl CompatSession {
    pub(super) fn new(writer: PrimaryWriter) -> Self {
        Self {
            ledger: Mutex::new(native_control::CompatLedger::default()),
            writer,
            backing_released: AtomicBool::new(false),
            renderer_outcomes: OnceLock::new(),
            capacity_epoch: AtomicU64::new(0),
            next_numeric_correlation: AtomicU32::new(1),
            capacity_wait: Mutex::new(()),
            capacity_changed: Condvar::new(),
        }
    }

    pub(super) fn attach_renderer_outcomes(
        &self,
        owner: &Arc<RendererOutcomes>,
    ) -> Result<(), HostAppError> {
        self.renderer_outcomes
            .set(Arc::downgrade(owner))
            .map_err(|_| {
                app_detail(
                    "renderer outcome",
                    "the session already owns its original outcome sender",
                )
            })
    }

    /// Wake the existing Core progress owner after the dispatcher retains its
    /// exact failure. This wake has no terminal, capacity or recovery authority.
    pub(super) fn wake_renderer_progress(&self) {
        let _ = self.writer.completed_source_progress();
    }

    pub(super) fn renderer_outcomes(&self) -> Option<Arc<RendererOutcomes>> {
        self.renderer_outcomes.get().and_then(Weak::upgrade)
    }

    pub(super) fn forward_native_capacity(&self) -> Result<(), HostAppError> {
        if let Some(owner) = self.renderer_outcomes.get().and_then(Weak::upgrade) {
            if self.backing_released.swap(false, Ordering::AcqRel) {
                owner.capacity()?;
            } else {
                owner.flush()?;
            }
        }
        Ok(())
    }
}

impl PrimaryRouterHandle {
    pub(super) fn renderer_compat_session(
        &self,
    ) -> Result<Option<Arc<CompatSession>>, HostAppError> {
        let Some(windows) = &self.windows else {
            return Ok(None);
        };
        Ok(windows
            .lock()
            .map_err(|_| {
                app_detail(
                    "renderer compatibility session",
                    "Window owner lock poisoned",
                )
            })?
            .compat()
            .cloned())
    }

    pub(super) fn service_renderer_native_capacity(&self) -> Result<(), HostAppError> {
        self.service_renderer_send()?;
        self.service_renderer_data()?;
        self.service_renderer_routes()?;
        self.renderer_compat_session()?
            .map_or(Ok(()), |compat| compat.forward_native_capacity())
    }
}

impl CompatSession {
    pub(super) fn native_capacity_epoch(&self) -> u64 {
        self.capacity_epoch.load(Ordering::Acquire)
    }

    pub(super) fn note_native_capacity(&self) {
        // This same owner has no payload mailbox. The condition wakes only the
        // retained original preflight on actual physical CONTROL disposal.
        if let Ok(_wait) = self.capacity_wait.lock() {
            self.capacity_epoch.fetch_add(1, Ordering::Release);
            self.capacity_changed.notify_all();
        }
        let _ = self.writer.completed_source_progress();
    }

    pub(super) fn wait_native_capacity(
        &self,
        observed: u64,
        deadline: std::time::Instant,
    ) -> Result<(), HostAppError> {
        let wait = self
            .capacity_wait
            .lock()
            .map_err(|_| app_detail("renderer preflight", "capacity wait lock poisoned"))?;
        if self.capacity_epoch.load(Ordering::Acquire) != observed {
            return Ok(());
        }
        let remaining = deadline
            .checked_duration_since(std::time::Instant::now())
            .ok_or_else(|| {
                app_detail("renderer preflight", "original capacity deadline expired")
            })?;
        let (_wait, timed) = self
            .capacity_changed
            .wait_timeout(wait, remaining)
            .map_err(|_| app_detail("renderer preflight", "capacity wait lock poisoned"))?;
        if timed.timed_out() && self.capacity_epoch.load(Ordering::Acquire) == observed {
            return Err(app_detail(
                "renderer preflight",
                "original capacity deadline expired",
            ));
        }
        Ok(())
    }
}

impl CompatSession {
    /// Registry has irreversibly closed the exact native `WindowRef`'s offers.
    /// Cancel unentered preflight and select logical retirement for a pending
    /// native Send, but keep its EVENT write, actual consumer, CONTROL and
    /// storage in the one ledger until their existing physical owners settle.
    pub(super) fn cancel_closed_native_preflight(&self, window: keld_ipc::window::WindowRef) {
        let mut changed = false;
        if let Ok(mut ledger) = self.ledger.lock() {
            if ledger
                .preflight
                .as_ref()
                .is_some_and(|preflight| preflight.window == window)
            {
                ledger.preflight = None;
                changed = true;
            }
            if let Some(record) = ledger.renderer_data.as_mut() {
                changed |= record.retire_closed_native_offers(window);
            }
        }
        // Post the existing progress wake AFTER the ledger lock. It may
        // complete real native Send custody; it does not publish a fake
        // consumer receipt or bypass the renderer's paid physical gates.
        if changed {
            self.wake_renderer_progress();
        }
    }
}

impl PrimaryRouterHandle {
    pub(in crate::app_session) fn compat_call_subscribed(
        &self,
        caller: &super::PrimaryCallerContext,
    ) -> bool {
        let mut admitted = false;
        super::with_primary_caller_locked(&self.current, &self.shutdown, caller, |_| {
            admitted = self.windows.as_ref().is_some_and(|windows| {
                windows
                    .lock()
                    .is_ok_and(|windows| windows.compat_call_subscribed(caller))
            });
            Ok(())
        })
        .is_ok()
            && admitted
    }
}
