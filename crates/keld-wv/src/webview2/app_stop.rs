//! Core's borrowed terminal fence at the existing native stop owner.
use crate::WvError;

pub(super) struct AppStopFence<'a> {
    before_stop: Option<&'a mut dyn FnMut() -> Result<(), WvError>>,
    state: FenceState,
}

enum FenceState {
    Pending,
    Admitted,
    Refused(Option<WvError>),
}

impl<'a> AppStopFence<'a> {
    pub(super) fn new(before_stop: Option<&'a mut dyn FnMut() -> Result<(), WvError>>) -> Self {
        Self {
            before_stop,
            state: FenceState::Pending,
        }
    }

    /// Repeated terminal observations reuse the same successful Core fence.
    /// Refusal is final and never executes the native close/release body.
    pub(super) fn run(&mut self, stop: impl FnOnce()) -> bool {
        if matches!(self.state, FenceState::Refused(_)) {
            return false;
        }
        if matches!(self.state, FenceState::Pending) {
            if let Some(before_stop) = self.before_stop.as_mut()
                && let Err(error) = before_stop()
            {
                eprintln!("KELD_WV_CORE_TERMINAL_UNPROVED {error}");
                self.state = FenceState::Refused(Some(error));
                return false;
            }
            self.state = FenceState::Admitted;
        }
        stop();
        true
    }

    pub(super) fn failed(&self) -> bool {
        matches!(self.state, FenceState::Refused(_))
    }

    pub(super) fn take_failure(&mut self) -> Option<WvError> {
        match &mut self.state {
            FenceState::Refused(error) => error.take(),
            FenceState::Pending | FenceState::Admitted => None,
        }
    }
}

#[cfg(test)]
mod tests;
