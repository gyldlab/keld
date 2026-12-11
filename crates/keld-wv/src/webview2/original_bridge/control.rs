//! Single charged startup CONTROL work on the current native position.
use super::current::Action;
use super::post::{PostAuthority, PostResult, PreparedControl};
use super::startup::BoundEntry;
use super::state::State;
use super::{Instant, OriginalBridge, WvError, failure};
use crate::renderer_bridge::{NativeControlReservation, RendererRoleWitness};
use crate::renderer_contract::CheckedNativeDocumentLease;
use crate::wv_link::HostRendererMessage;

/// One existing native position; startup and route controls cannot overlap.
pub(super) enum NativeOperation {
    Startup(StartupControl),
    Route(super::route::RouteControl),
    Event(Option<super::event::NativeEvent>),
    Call(super::calls::CallPublication),
    SendResult(super::calls::SendPublication),
    Numeric(super::numeric::NumericPublication),
}

impl NativeOperation {
    pub(super) fn dispose_if_quiescent(&mut self) -> Action {
        match self {
            Self::Startup(control) => control.dispose_if_quiescent(),
            Self::Route(control) => control.dispose_if_quiescent(),
            Self::Call(call) => call.dispose_if_quiescent(),
            Self::SendResult(result) => result.dispose_if_quiescent(),
            Self::Numeric(result) => result.dispose_if_quiescent(),
            Self::Event(_) => Action::Keep,
        }
    }

    pub(super) fn retire(&mut self, bridge: &OriginalBridge) -> Result<Action, WvError> {
        if matches!(self, Self::Event(_)) {
            self.drive(bridge)
        } else {
            Ok(self.dispose_if_quiescent())
        }
    }

    pub(super) fn drive(&mut self, bridge: &OriginalBridge) -> Result<Action, WvError> {
        match self {
            Self::Startup(control) => control.drive(bridge),
            Self::Route(control) => control.drive(bridge),
            Self::Call(call) => call.drive(bridge),
            Self::SendResult(result) => result.drive(bridge),
            Self::Numeric(result) => result.drive(bridge),
            Self::Event(slot) => {
                let event = slot
                    .as_mut()
                    .ok_or_else(|| failure("current DATA lost its original body"))?;
                event.drive(bridge)?;
                let mut state = bridge
                    .state
                    .try_borrow_mut()
                    .map_err(|_| failure("DATA parking met retained binding state"))?;
                if state.pending_event.is_some() {
                    return Err(failure("second native DATA cannot replace the original"));
                }
                // Move the same original body after the native turn. Its charge
                // remains held, while subsequent CONTROL can use current.
                state.pending_event = slot.take();
                Ok(Action::Dispose)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum StartupKind {
    Bound(BoundEntry),
    Registered,
}

impl StartupKind {
    const fn carrier(self) -> HostRendererMessage<'static> {
        match self {
            Self::Bound(_) => HostRendererMessage::Bound { ready: false },
            Self::Registered => HostRendererMessage::AppRegistered,
        }
    }
}

pub(super) struct StartupControl {
    kind: StartupKind,
    document: CheckedNativeDocumentLease,
    role: RendererRoleWitness,
    epoch: [u8; 32],
    prepared: Option<PreparedControl>,
    charge: Option<NativeControlReservation>,
}

impl StartupControl {
    pub(super) fn dispose_if_quiescent(&mut self) -> Action {
        if let Some(prepared) = self.prepared.take() {
            match prepared.into_charge_after_close() {
                Ok(charge) => self.charge = Some(charge),
                Err(retained) => {
                    self.prepared = Some(retained);
                    return Action::Keep;
                }
            }
        }
        Action::Dispose
    }

    fn drive(&mut self, bridge: &OriginalBridge) -> Result<Action, WvError> {
        if bridge.retired.get()
            || bridge.faulted.get()
            || !self.document.is_current()
            || !self.role.is_live()
        {
            return Ok(self.dispose_if_quiescent());
        }
        if self.prepared.is_none() {
            let charge = self
                .charge
                .take()
                .ok_or_else(|| failure("startup publication lost its Core CONTROL charge"))?;
            let epoch = std::str::from_utf8(&self.epoch)
                .map_err(|_| failure("startup epoch is not UTF-8"))?;
            match PreparedControl::prepare(
                &self.kind.carrier(),
                epoch,
                self.document.clone(),
                PostAuthority::Current(self.role.clone()),
                charge,
            ) {
                Ok(prepared) => self.prepared = Some(prepared),
                Err(error) => {
                    self.charge = Some(error.charge);
                    return Err(failure(error.detail));
                }
            }
        }
        let kind = self.kind;
        let prepared = self
            .prepared
            .as_mut()
            .ok_or_else(|| failure("prepared startup CONTROL disappeared"))?;
        let result = prepared.post_with_entry(&bridge.resource, &mut |lease, epoch, owner| {
            let Ok(mut state) = bridge.state.try_borrow_mut() else {
                return false;
            };
            if bridge.retired.get()
                || bridge.faulted.get()
                || !state.matches(owner, lease, epoch, matches!(kind, StartupKind::Registered))
            {
                return false;
            }
            match kind {
                StartupKind::Bound(entry) => {
                    let State {
                        startup, binding, ..
                    } = &mut *state;
                    startup.as_mut().is_some_and(|receipt| {
                        receipt.begin_bound(entry, binding, owner, Instant::now())
                    })
                }
                StartupKind::Registered => {
                    if !state.registration_ack_pending
                        || state.binding.registration_notice().is_some()
                        || state.startup.as_ref().is_none_or(|startup| {
                            startup.expired(&state.binding, owner, Instant::now())
                        })
                    {
                        return false;
                    }
                    state.registration_ack_pending = false;
                    true
                }
            }
        });
        match result {
            PostResult::Returned(Ok(())) => {
                if matches!(kind, StartupKind::Registered) {
                    bridge.record_registered_post_return(&self.document)?;
                }
                Ok(self.dispose_if_quiescent())
            }
            PostResult::AlreadyReturned | PostResult::NotAdmitted => {
                Ok(self.dispose_if_quiescent())
            }
            PostResult::Returned(Err(_)) => {
                Err(failure("native startup CONTROL returned a failure"))
            }
            PostResult::OutcomeUnknown => Err(failure(
                "native startup CONTROL return is unproved; custody retained",
            )),
        }
    }
}

struct DriveTurn<'a>(&'a OriginalBridge);
impl Drop for DriveTurn<'_> {
    fn drop(&mut self) {
        self.0.driving.set(false);
    }
}

impl OriginalBridge {
    pub(in crate::webview2) fn drive_on_ui(&self) -> Result<(), WvError> {
        if self.callback_depth.get().is_none() {
            self.fail("original bridge lost callback depth");
            return Err(failure("original bridge lost callback depth"));
        }
        if self.callback_depth.get() != Some(0) || self.capturing.get() || self.installing.get() {
            return Ok(());
        }
        if self.driving.replace(true) {
            self.fail("selected startup service reentered");
            return Err(failure("selected startup service reentered"));
        }
        let _turn = DriveTurn(self);
        let result = (|| {
            if self.retired.get() {
                self.clear_closed_registrations();
                if !self.current.is_empty() {
                    self.current.drive(|control| control.retire(self))?;
                }
                self.flush_pending_event()?;
                self.service_calls_on_ui()?;
                self.service_numeric_on_ui()?;
                return Ok(());
            }
            if self.faulted.get() {
                self.service_numeric_on_ui()?;
                return Err(failure("selected startup bridge is faulted"));
            }
            self.synchronize_commit()?;
            self.flush_registration()?;
            self.flush_pending_event()?;
            self.service_calls_on_ui()?;
            self.service_numeric_on_ui()?;
            self.stage_control()?;
            self.stage_call_publication()?;
            if !self.current.is_empty() && self.current.drive(|control| control.drive(self))? {
                // Actual disposal opens the same position for a retained Host outcome.
                self.wake();
            }
            // Scheduled fixture replay is AFTER the actual B Registered
            // native return and the live paid RouteState post. This same
            // creating-STA turn completes before B can dispatch a new callback.
            #[cfg(all(feature = "profile-test-hooks", debug_assertions))]
            self.deliver_actual_a_after_b_for_test()?;
            Ok(())
        })();
        if result.is_err() {
            self.fail("selected startup service failed");
        }
        result
    }

    fn stage_control(&self) -> Result<(), WvError> {
        if !self.current.is_empty() {
            return Ok(());
        }
        let (kind, document, role, epoch) = {
            let nav = self
                .navigation
                .try_borrow()
                .map_err(|_| failure("startup owner borrowed"))?;
            let state = self
                .state
                .try_borrow()
                .map_err(|_| failure("startup state borrowed"))?;
            let Some(document) = nav.current_document() else {
                return Ok(());
            };
            let Some(startup) = state.startup.as_ref() else {
                return Ok(());
            };
            let now = Instant::now();
            if startup.expired(&state.binding, nav.document(), now) {
                return Err(failure(
                    "actual selected document startup receipt timed out",
                ));
            }
            let kind = if state.registration_ack_pending
                && state.binding.registration_notice().is_none()
            {
                Some(StartupKind::Registered)
            } else {
                startup
                    .next_bound(&state.binding, nav.document(), now)
                    .map(StartupKind::Bound)
            };
            let Some(kind) = kind else {
                return Ok(());
            };
            let role = nav
                .host_role()
                .filter(|role| role.is_live())
                .cloned()
                .ok_or_else(|| failure("startup lost its actual load caller"))?;
            (kind, document, role, state.epoch()?)
        };
        let text =
            std::str::from_utf8(&epoch).map_err(|_| failure("startup epoch is not UTF-8"))?;
        let encoded = kind
            .carrier()
            .encoded_len(text)
            .map_err(|_| failure("invalid canonical startup control"))?;
        let Some(charge) =
            role.try_reserve_native_control(encoded, 1024 + std::mem::size_of::<StartupControl>())
        else {
            return Ok(());
        };
        let mut pending = Some(StartupControl {
            kind,
            document,
            role,
            epoch,
            prepared: None,
            charge: Some(charge),
        });
        if !self.current.attach(&mut pending, NativeOperation::Startup) {
            return Err(failure("startup control position became occupied"));
        }
        Ok(())
    }
}
