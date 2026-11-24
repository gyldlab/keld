//! One native measurement belongs to one Host attempt. A replaced attempt cannot publish it.
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use super::OriginalNavigation;
use crate::engine::{NativeNavigationContext, OriginalNavigationFact};
use crate::renderer_contract::{
    NativeAttemptObservation, NativeDocumentStamp, NativeUnitPinchFinish,
};
use crate::resource_intake::{MAX_PENDING_METADATA_BYTES, RetainedByteCredit};

pub(super) enum FinishState {
    Unselected,
    Awaiting,
    Measuring(Rc<ScaleRead>),
    Published,
}

impl FinishState {
    pub(super) fn pending(&self) -> bool {
        matches!(self, Self::Awaiting | Self::Measuring(_))
    }
}

/// COM may call back before submission returns. Both outcomes precede publication.
pub(in crate::webview2) struct ScaleRead {
    stamp: NativeDocumentStamp,
    submitted: Cell<bool>,
    result: Cell<Option<bool>>,
    // The browser may retain the callback even after retirement. Its credit lives with the receipt.
    _credit: RetainedByteCredit,
}

impl ScaleRead {
    pub(in crate::webview2) fn submitted(&self) {
        self.submitted.set(true);
    }

    pub(in crate::webview2) fn complete(&self, is_unit: bool) {
        self.result
            .set(Some(self.result.get().is_none() && is_unit));
    }
}

impl OriginalNavigation {
    pub(in crate::webview2) fn begin_unit_pinch_read(
        &mut self,
        stamp: NativeDocumentStamp,
        now: Instant,
    ) -> Result<Option<Rc<ScaleRead>>, &'static str> {
        if self.current_document().is_none_or(|lease| {
            lease.stamp() != stamp || !lease.is_current() || !lease.belongs_to_source(&self.source)
        }) {
            return Err("unit pinch measurement requires its actual committed document");
        }
        let active = self
            .active
            .as_mut()
            .ok_or("unit pinch measurement lost its load")?;
        if !matches!(active.unit_pinch, FinishState::Awaiting) {
            return Ok(None);
        }
        if !active.finish_observed
            || now >= active.deadline
            || active.context.is_none()
            || active.role.as_ref().is_none_or(|role| !role.is_live())
        {
            return Err(
                "unit pinch measurement requires its live load owner before the original deadline",
            );
        }
        let credit = RetainedByteCredit::reserve(
            &self.source.retained_credit_account(),
            MAX_PENDING_METADATA_BYTES,
        )
        .map_err(|_| "unit pinch observation exhausted the source metadata budget")?;
        let read = Rc::new(ScaleRead {
            stamp,
            submitted: Cell::new(false),
            result: Cell::new(None),
            _credit: credit,
        });
        active.unit_pinch = FinishState::Measuring(Rc::clone(&read));
        Ok(Some(read))
    }

    pub(in crate::webview2) fn take_unit_pinch_finish(
        &mut self,
        now: Instant,
    ) -> Option<(NativeNavigationContext, OriginalNavigationFact)> {
        if !self.callbacks_inactive() || self.posts_held() {
            return None;
        }
        let active = self.active.as_ref()?;
        let context = active.context?;
        let FinishState::Measuring(read) = &active.unit_pinch else {
            return None;
        };
        if !read.submitted.get() {
            return None;
        }
        let unit = read.result.get()?;
        let stamp = read.stamp;
        let attempt = active.attempt;
        let current = self.current_document();
        let admitted = unit
            && now < active.deadline
            && active
                .role
                .as_ref()
                .is_some_and(crate::renderer_bridge::RendererRoleWitness::is_live)
            && current.as_ref().is_some_and(|lease| {
                lease.stamp() == stamp
                    && lease.is_current()
                    && lease.belongs_to_source(&self.source)
            });
        if admitted {
            self.active.as_mut()?.unit_pinch = FinishState::Published;
            return Some((
                context,
                OriginalNavigationFact::FinishedUnitPinchV1 {
                    proof: NativeUnitPinchFinish(stamp),
                },
            ));
        }
        let revoked = self.document.current_stamp().map(NativeDocumentStamp);
        self.fail_attempt(attempt);
        Some((
            context,
            OriginalNavigationFact::Failed {
                attempt: NativeAttemptObservation(attempt),
                revoked,
            },
        ))
    }
}
