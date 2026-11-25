//! Private compilation/fixture candidate. Only the fixed inert observation
//! crosses crates in explicitly eligible debug fixtures; no authority is active.
#![forbid(unsafe_code)]
#![allow(dead_code)] // The AppKit adapters compile; no panel is presented in tests.
#[cfg(all(
    feature = "b2-composition-test",
    debug_assertions,
    keld_native_b2_composition_eligible
))]
mod composition_fixture;
mod frame;
mod retained;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui;
#[cfg(all(
    feature = "b2-composition-test",
    debug_assertions,
    keld_native_b2_composition_eligible
))]
pub use composition_fixture::observe_b2_composition_fixture;

#[cfg(test)]
use super::{DialogReplyV1, macos_file::MacFilePanel};
use frame::{MAX_PAYLOAD, digest};
#[cfg(test)]
use keld_ipc::IpcError;
use keld_ipc::{frame::CorrelationId, window::WindowRef};
use retained::{
    Capture, CreatedOrdinary, Effect, Lineage, MAX_RECOVERIES, MAX_RETAINED_FRAME_BYTES,
    ObjectDisplay, PreparedExisting,
};
use std::{
    collections::HashSet,
    fmt::Write as _,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

const PAGE_BYTES: usize = 4096;
const MAX_PAGE_TEXT: usize = 24 * 1024;
const DEADLINE: Duration = Duration::from_secs(60);
const FILE_EFFECT_BUDGET: Duration = Duration::from_secs(5);
const MAX_NATIVE_SHEETS: u32 = 4096;
const MAX_ORDINARY: usize = 32;
// Bound the private fixture's session-lifetime admission history. Exhaustion
// refuses instead of evicting an identity and accidentally reviving it.
const MAX_OWNER_ADMISSIONS: usize = 4096;

fn effect_deadline(overall: Instant, admitted_at: Instant) -> Instant {
    overall.min(admitted_at + FILE_EFFECT_BUDGET)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Open,
    Fresh,
    Existing,
}

// Private modeled observations. G/window/navigation are correlation, not
// credentials. The actual opaque principal and native lease stay in Core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OwnerObservation {
    window: WindowRef,
    navigation: u64,
    generation: [u8; 16],
}
impl OwnerObservation {
    fn valid(self) -> bool {
        self.window.id.0 != 0
            && self.window.incarnation.0 != 0
            && self.navigation != 0
            && self.generation != [0; 16]
    }
}

// Native-local, nonserialized fixture identity. A checked session identity
// scopes attachment ordinals to the Machine that minted them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Attachment {
    session: u64,
    ordinal: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owner {
    attachment: Attachment,
    window: WindowRef,
    navigation: u64,
    generation: [u8; 16],
}
impl Owner {
    fn observation(self) -> OwnerObservation {
        OwnerObservation {
            window: self.window,
            navigation: self.navigation,
            generation: self.generation,
        }
    }
    fn valid(self) -> bool {
        self.attachment.session != 0 && self.attachment.ordinal != 0 && self.observation().valid()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    owner: Owner,
    operation: [u8; 16],
    sequence: u64,
    purpose: Purpose,
}
struct ExistingReviewRequest {
    key: Key,
    nonce: u64,
    correlation: CorrelationId,
    now: Instant,
    deadline: Instant,
    next: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Picker,
    Discovered,
    Object,
    InspectReady,
    Bytes,
    Fresh,
    Existing,
    Ready,
    Running,
    Done,
    Draining,
    Revoked,
    Fenced,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    key: Key,
    operation_ordinal: u64,
    nonce: u64,
    correlation: CorrelationId,
    stage: Stage,
    page: usize,
    presentation: [u8; 32],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Cancel,
    Previous,
    Next,
    Confirm,
}

enum Discovery {
    Cancel,
    Hint(PathBuf),
}

#[cfg(test)]
fn native_error() -> IpcError {
    IpcError::Protocol {
        detail: "B2 candidate discovery invalid",
    }
}

// Adapter for exact existing MacFilePanel. The only source of a native discovery
// is its existing physical-drain outcome. This is deliberately path-only.
#[cfg(test)]
fn poll_picker(panel: &mut MacFilePanel, purpose: Purpose) -> Result<Option<Discovery>, IpcError> {
    let Some(reply) = panel.poll_outcome()? else {
        return Ok(None);
    };
    if !panel.quiescent() {
        return Err(native_error());
    }
    let outcome = match (purpose, reply) {
        (
            Purpose::Open,
            DialogReplyV1::Open {
                canceled: true,
                file_paths,
            },
        ) if file_paths.is_empty() => Discovery::Cancel,
        (
            Purpose::Open,
            DialogReplyV1::Open {
                canceled: false,
                file_paths,
            },
        ) if file_paths.len() == 1 => Discovery::Hint(PathBuf::from(&file_paths[0])),
        (
            Purpose::Fresh,
            DialogReplyV1::Save {
                canceled: true,
                file_path,
            },
        ) if file_path.is_empty() => Discovery::Cancel,
        (
            Purpose::Fresh,
            DialogReplyV1::Save {
                canceled: false,
                file_path,
            },
        ) if !file_path.is_empty() => Discovery::Hint(PathBuf::from(file_path)),
        _ => return Err(native_error()),
    };
    Ok(Some(outcome))
}

fn escaped(s: &str) -> String {
    s.chars().flat_map(char::escape_default).collect()
}
fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(s, "{byte:02x}");
    }
    s
}
fn object_text(o: &ObjectDisplay) -> String {
    let mut s = format!(
        "Captured folder: {}\nLocal APFS; directory device: {} inode: {}\nDirectory uid: {} gid: {} mode: {:o}\nExact leaf: {}\n",
        escaped(&o.parent_path),
        o.parent.device,
        o.parent.inode,
        o.parent_uid,
        o.parent_gid,
        o.parent_mode,
        escaped(&o.leaf)
    );
    if let (Some(file), Some(path), Some(n)) = (o.file, &o.file_path, o.length) {
        let _ = write!(
            s,
            "Captured file: {}\nFile device: {} inode: {}\nObserved size: {} bytes\n",
            escaped(path),
            file.device,
            file.inode,
            n
        );
    }
    if let Some((uid, gid, mode)) = o.file_owner {
        let _ = writeln!(s, "File uid: {uid} gid: {gid} mode: {mode:o}");
    }
    s
}
fn page_count(bytes: &[u8]) -> usize {
    bytes.len().div_ceil(PAGE_BYTES).max(1)
}
fn page_text(bytes: &[u8], page: usize, captured_digest: [u8; 32]) -> Option<String> {
    if bytes.len() > MAX_PAYLOAD || page >= page_count(bytes) {
        return None;
    }
    let offset = page.checked_mul(PAGE_BYTES)?;
    let end = offset.checked_add(PAGE_BYTES)?.min(bytes.len());
    let mut s = format!(
        "Captured immutable bytes. Page {}/{}; offsets {}..{}; total {} bytes.\nSHA-256: {}\n\n",
        page + 1,
        page_count(bytes),
        offset,
        end,
        bytes.len(),
        hex(&captured_digest)
    );
    for (line, chunk) in bytes.get(offset..end)?.chunks(16).enumerate() {
        let _ = write!(s, "{:08x}: ", offset + line * 16);
        for &b in chunk {
            // Reversible byte escape: no control, bidi, links or active markup.
            let _ = write!(s, "\\x{b:02x}");
        }
        s.push('\n');
    }
    (s.len() <= MAX_PAGE_TEXT).then_some(s)
}

struct Review {
    stamp: Stamp,
    message: &'static str,
    body: String,
    choices: Vec<Choice>,
}
impl Review {
    fn labels(&self) -> Vec<String> {
        self.choices
            .iter()
            .map(|choice| {
                match choice {
                    Choice::Cancel => "Cancel",
                    Choice::Previous => "Previous page",
                    Choice::Next => "Next page",
                    Choice::Confirm if self.stamp.stage == Stage::Object => {
                        "Inspect this captured file"
                    }
                    Choice::Confirm if self.stamp.stage == Stage::Fresh => "Create this new file",
                    Choice::Confirm if self.stamp.stage == Stage::Existing => {
                        "Update this retained document"
                    }
                    Choice::Confirm => "Open these captured bytes",
                }
                .into()
            })
            .collect()
    }
}

struct Machine {
    session: u64,
    current: Option<Owner>,
    admission_high_water: u64,
    seen_generations: HashSet<[u8; 16]>,
    high_water: u64,
    operation_high_water: u64,
    current_sequence: u64,
    stage: Stage,
    key: Option<Key>,
    pending: Option<Stamp>,
    ready: Option<Stamp>,
    running: Option<Stamp>,
    deadline: Option<Instant>,
    discovery: Option<PathBuf>,
    capture: Option<Capture>,
    inspection_reads: u32,
    bytes: Option<Vec<u8>>,
    bytes_digest: Option<[u8; 32]>,
    page: usize,
    sheets: u32,
    // The one Host-session custody owner. Active and parked entries share
    // global caps; no G/window/Bun retirement evicts a protected role.
    ordinary: Option<Lineage>,
    parked: Vec<Lineage>,
    retired: bool,
    current_live: bool,
    close_fault: bool,
    issued_fresh: Option<(Stamp, Effect, Option<CreatedOrdinary>, Instant)>,
    existing: Option<PreparedExisting>,
}
impl Machine {
    fn new() -> Option<Self> {
        static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
        let session = NEXT_SESSION
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        Some(Self {
            session,
            current: None,
            admission_high_water: 0,
            seen_generations: HashSet::new(),
            high_water: 0,
            operation_high_water: 0,
            current_sequence: 0,
            stage: Stage::Idle,
            key: None,
            pending: None,
            ready: None,
            running: None,
            deadline: None,
            discovery: None,
            capture: None,
            inspection_reads: 0,
            bytes: None,
            bytes_digest: None,
            page: 0,
            sheets: 0,
            ordinary: None,
            parked: Vec::new(),
            retired: false,
            current_live: false,
            close_fault: false,
            issued_fresh: None,
            existing: None,
        })
    }
    fn is_current(&self, now: Instant) -> bool {
        !self.retired
            && self.current_live
            && self.key.is_some_and(|key| Some(key.owner) == self.current)
            && self
                .deadline
                .is_some_and(|end| now.max(Instant::now()) < end)
    }
    fn file_deadline(&self, now: Instant) -> Option<Instant> {
        self.deadline.map(|overall| {
            let admitted = effect_deadline(overall, now.min(Instant::now()));
            self.existing
                .as_ref()
                .map_or(admitted, |prepared| admitted.min(prepared.deadline()))
        })
    }
    fn revoke(&mut self) {
        // Revoking intent is not physical drain. Retain the exact native stamp.
        self.stage = if matches!(self.stage, Stage::Running | Stage::Fenced) {
            Stage::Fenced
        } else if self.pending.is_some() {
            Stage::Draining
        } else {
            Stage::Revoked
        };
        self.ready = None;
        self.discovery = None;
        self.bytes = None;
        self.bytes_digest = None;
        if self.capture.take().is_some_and(|c| !c.close()) {
            self.close_fault = true;
            self.stage = Stage::Fenced;
        }
        if self.existing.take().is_some_and(|c| !c.close()) {
            self.close_fault = true;
            self.stage = Stage::Fenced;
        }
        // An issued effect receipt owns provisional custody until an exact
        // terminal observation is consumed. Revocation alone cannot settle it.
        if self.issued_fresh.is_some() {
            self.stage = Stage::Fenced;
        }
    }
    // Only a physically drained matching native stage can release retirement.
    fn drain_retired(&mut self, stamp: Stamp) -> bool {
        if !matches!(self.stage, Stage::Draining | Stage::Fenced) || self.pending != Some(stamp) {
            return false;
        }
        self.pending = None;
        if self.stage == Stage::Draining {
            self.stage = Stage::Revoked;
        }
        true
    }
    fn custody_stats(&self) -> (usize, usize, usize) {
        let all = self.ordinary.iter().chain(self.parked.iter());
        all.fold((0, 0, 0), |(d, r, b), item| {
            let (count, bytes) = item.stats();
            (d + 1, r + count, b + bytes)
        })
    }
    fn spare_recoveries(&self) -> usize {
        MAX_RECOVERIES.saturating_sub(self.custody_stats().1)
    }
    fn roles_disjoint(&self) -> bool {
        let all: Vec<_> = self.ordinary.iter().chain(self.parked.iter()).collect();
        all.iter().enumerate().all(|(index, lineage)| {
            lineage.identity().is_some_and(|identity| {
                all[..index]
                    .iter()
                    .all(|other| other.identity() != Some(identity))
                    && all.iter().all(|other| !other.protects(identity))
            })
        })
    }
    fn parked_protection_current(&mut self, deadline: Instant) -> bool {
        if Instant::now() >= deadline || !self.roles_disjoint() {
            return false;
        }
        // Every parked role still belongs to the same bounded Host-session
        // owner. Recheck actual protected evidence, never a cached flag.
        for index in 0..self.parked.len() {
            let spare = self.spare_recoveries();
            if !self.parked[index].protection_current(spare, deadline) {
                return false;
            }
        }
        self.roles_disjoint() && Instant::now() < deadline
    }
    fn park_active(&mut self, owner: Owner) -> bool {
        if !self.ordinary.as_ref().is_some_and(|d| d.attached(owner)) {
            return false;
        }
        let Some(mut d) = self.ordinary.take() else {
            return false;
        };
        if !d.park(owner) {
            self.ordinary = Some(d);
            return false;
        }
        self.parked.push(d);
        true
    }
    // Fixture only. The real main/Guard admission cut is absent. A modeled
    // observation can neither replace a live attachment nor settle old work.
    fn admit(&mut self, observed: OwnerObservation) -> Option<Owner> {
        if self.retired || !observed.valid() {
            return None;
        }
        if self.current_live {
            return self.current.filter(|owner| owner.observation() == observed);
        }
        if self.pending.is_some()
            || self.running.is_some()
            || self.existing.is_some()
            || self.issued_fresh.is_some()
            || self.ordinary.is_some()
            || self.close_fault
            || !matches!(self.stage, Stage::Idle | Stage::Done | Stage::Revoked)
            || self.seen_generations.contains(&observed.generation)
            || self.seen_generations.len() >= MAX_OWNER_ADMISSIONS
        {
            return None;
        }
        let ordinal = self.admission_high_water.checked_add(1)?;
        let owner = Owner {
            attachment: Attachment {
                session: self.session,
                ordinal,
            },
            window: observed.window,
            navigation: observed.navigation,
            generation: observed.generation,
        };
        self.current = Some(owner);
        self.admission_high_water = ordinal;
        self.seen_generations.insert(observed.generation);
        self.current_sequence = 0;
        self.current_live = true;
        Some(owner)
    }

    // Exact modeled retirement intent; it does not stand for physical drain.
    fn retire_attachment(&mut self, owner: Owner) -> bool {
        if self.retired || !self.current_live || self.current != Some(owner) {
            return false;
        }
        self.current_live = false;
        self.revoke();
        true
    }

    // The existing matching callback clears pending custody. Only then can
    // an exact retired attachment park its retained provenance.
    fn settle_attachment_retirement(&mut self, owner: Owner) -> bool {
        if self.retired
            || self.current_live
            || self.current != Some(owner)
            || self.pending.is_some()
            || self.running.is_some()
            || self.existing.is_some()
            || self.issued_fresh.is_some()
            || self.close_fault
            || !matches!(self.stage, Stage::Idle | Stage::Done | Stage::Revoked)
        {
            return false;
        }
        self.ordinary.is_none() || self.park_active(owner)
    }

    // App sequence is per-attachment correlation, not a Host-wide ordinal.
    fn reserve_operation(&mut self, key: Key) -> bool {
        if key.sequence <= self.current_sequence {
            return false;
        }
        let Some(ordinal) = self.operation_high_water.checked_add(1) else {
            return false;
        };
        self.operation_high_water = ordinal;
        self.current_sequence = key.sequence;
        self.key = Some(key);
        true
    }

    // Test-only trusted close-completion seam. Core must provide the exact
    // physically observed document close event; this is not an app-visible token.
    fn park_after_native_close(
        &mut self,
        owner: Owner,
        nonce: u64,
        correlation: CorrelationId,
    ) -> bool {
        if self.retired
            || !self.current_live
            || Some(owner) != self.current
            || !matches!(self.stage, Stage::Done | Stage::Revoked)
            || self.pending.is_some()
            || self.running.is_some()
            || self.existing.is_some()
            || self.issued_fresh.is_some()
            || nonce <= self.high_water
            || correlation.0 == 0
        {
            return false;
        }
        if !self.park_active(owner) {
            return false;
        }
        self.high_water = nonce;
        self.current_live = false;
        true
    }
    // Final Host retirement, never an ordinary G/Bun/window transition.
    // An undrained operation remains fenced and cannot report settled retirement.
    fn retire_provenance(&mut self, owner: Owner) -> bool {
        if Some(owner) != self.current {
            return false;
        }
        self.revoke();
        self.retired = true;
        self.current_live = false;
        // Preserve session-owned witnesses while a native modal or effect
        // remains unsettled. A later exact drain can allow a new retirement
        // attempt; an unknown effect remains fenced.
        if self.pending.is_some()
            || self.running.is_some()
            || self.issued_fresh.is_some()
            || self.stage == Stage::Fenced
            || self.close_fault
        {
            return false;
        }
        let mut closed = self.ordinary.take().is_none_or(Lineage::close);
        for d in self.parked.drain(..) {
            closed = d.close() && closed;
        }
        if !closed {
            self.close_fault = true;
            self.stage = Stage::Fenced;
        }
        !self.close_fault
            && self.pending.is_none()
            && self.running.is_none()
            && self.stage != Stage::Fenced
    }
    fn timeout(&mut self, now: Instant) {
        if !self.is_current(now) {
            self.revoke();
        }
    }
    fn stamp(
        &mut self,
        nonce: u64,
        correlation: CorrelationId,
        presentation: [u8; 32],
    ) -> Option<Stamp> {
        if nonce <= self.high_water
            || correlation.0 == 0
            || self.pending.is_some()
            || self.sheets >= MAX_NATIVE_SHEETS
        {
            return None;
        }
        let key = self.key?;
        self.high_water = nonce;
        self.sheets += 1;
        let stamp = Stamp {
            key,
            operation_ordinal: self.operation_high_water,
            nonce,
            correlation,
            stage: self.stage,
            page: self.page,
            presentation,
        };
        self.pending = Some(stamp);
        Some(stamp)
    }
    fn begin(
        &mut self,
        key: Key,
        nonce: u64,
        correlation: CorrelationId,
        now: Instant,
        deadline: Instant,
        fresh_payload: Option<Vec<u8>>,
    ) -> Option<Stamp> {
        if self.retired
            || !self.current_live
            || self.pending.is_some()
            || !matches!(self.stage, Stage::Idle | Stage::Done | Stage::Revoked)
            || Some(key.owner) != self.current
            || !key.owner.valid()
            || key.operation == [0; 16]
            || key.sequence <= self.current_sequence
            || nonce <= self.high_water
            || correlation.0 == 0
            || deadline <= now
            || deadline.duration_since(now) > DEADLINE
            || self.ordinary.is_some()
            || (key.purpose == Purpose::Fresh && self.custody_stats().0 >= MAX_ORDINARY)
            || !match (&key.purpose, &fresh_payload) {
                (Purpose::Open, None) => true,
                (Purpose::Fresh, Some(bytes)) => !bytes.is_empty() && bytes.len() <= MAX_PAYLOAD,
                _ => false,
            }
        {
            return None;
        }
        if !self.reserve_operation(key) {
            return None;
        }
        self.deadline = Some(deadline);
        self.stage = Stage::Picker;
        self.ready = None;
        self.running = None;
        self.inspection_reads = 0;
        self.bytes_digest = fresh_payload.as_deref().map(digest);
        self.bytes = fresh_payload;
        self.page = 0;
        self.sheets = 0;
        self.stamp(nonce, correlation, [0; 32])
    }
    // Only an attached exclusive-created lineage can enter this Save-specific
    // path. Snapshot publication is a separate preserve-only effect before
    // the additional native update confirmation. Test-only, no wire route.
    fn begin_existing(
        &mut self,
        request: ExistingReviewRequest,
        accepts_diagram: impl Fn(&str) -> bool,
    ) -> Option<Review> {
        let ExistingReviewRequest {
            key,
            nonce,
            correlation,
            now,
            deadline,
            next,
        } = request;
        if self.retired
            || !self.current_live
            || key.purpose != Purpose::Existing
            || Some(key.owner) != self.current
            || !key.owner.valid()
            || key.operation == [0; 16]
            || key.sequence <= self.current_sequence
            || self.pending.is_some()
            || self.running.is_some()
            || !matches!(self.stage, Stage::Done | Stage::Revoked)
            || self.existing.is_some()
            || nonce <= self.high_water
            || correlation.0 == 0
            || deadline <= now
            || deadline.duration_since(now) > DEADLINE
            || !self
                .ordinary
                .as_ref()
                .is_some_and(|d| d.attached(key.owner))
        {
            return None;
        }
        if !self.reserve_operation(key) {
            return None;
        }
        self.deadline = Some(deadline);
        self.stage = Stage::Existing;
        self.ready = None;
        self.sheets = 0;
        self.page = 0;
        let end = self.file_deadline(now)?;
        if !self.parked_protection_current(end) {
            self.stage = Stage::Revoked;
            return None;
        }
        let (_, count, bytes) = self.custody_stats();
        let spare_recoveries = MAX_RECOVERIES.saturating_sub(count);
        let spare_bytes = MAX_RETAINED_FRAME_BYTES.saturating_sub(bytes);
        let result = self.ordinary.as_mut()?.prepare(
            key,
            next,
            end,
            spare_recoveries,
            spare_bytes,
            accepts_diagram,
        );
        match result {
            Ok(prepared) => self.existing = Some(prepared),
            Err(effect) => {
                self.stage = if effect == Effect::Unknown {
                    Stage::Fenced
                } else {
                    Stage::Revoked
                };
                return None;
            }
        }
        // Preparation and presentation share the original effect deadline.
        let review = self.existing_review(nonce, correlation, end);
        if review.is_none() {
            self.revoke();
        }
        review
    }
    fn execute_existing(
        &mut self,
        key: Key,
        now: Instant,
        after_check: impl FnOnce(),
        inject_partial: bool,
    ) -> Option<Effect> {
        if !self.is_current(now) {
            self.revoke();
            return None;
        }
        if key.purpose != Purpose::Existing
            || self.key != Some(key)
            || self.stage != Stage::Ready
            || self
                .ready
                .is_none_or(|s| s.key != key || s.stage != Stage::Existing)
        {
            return None;
        }
        let deadline = self.file_deadline(now)?;
        let prepared = self.existing.take()?;
        let stamp = self.ready.take()?;
        self.stage = Stage::Running;
        self.running = Some(stamp);
        let mut effect = if self.parked_protection_current(deadline) {
            let spare = self.spare_recoveries();
            match self.ordinary.as_mut() {
                Some(d) => prepared.execute(d, key, deadline, spare, after_check, inject_partial),
                None => {
                    if prepared.close() {
                        Effect::RefusedBeforeMutation
                    } else {
                        Effect::Unknown
                    }
                }
            }
        } else if prepared.close() {
            Effect::RefusedBeforeMutation
        } else {
            Effect::Unknown
        };
        if effect == Effect::Observed
            && (!self.parked_protection_current(deadline) || !self.is_current(now))
        {
            effect = Effect::Unknown;
        }
        self.running = None;
        self.stage = if effect == Effect::Unknown {
            Stage::Fenced
        } else {
            Stage::Done
        };
        Some(effect)
    }

    // This accepts only a result from the privately retained native panel in the
    // proposed Core composition. Tests model the event; no wire route exists.
    fn picker_drained(&mut self, stamp: Stamp, outcome: Discovery, now: Instant) -> bool {
        if !self.is_current(now) {
            self.revoke();
        }
        if matches!(self.stage, Stage::Draining | Stage::Fenced) {
            if stamp.stage == Stage::Picker {
                let _ = self.drain_retired(stamp);
            }
            return false;
        }
        if self.stage != Stage::Picker || self.pending != Some(stamp) {
            return false;
        }
        self.pending = None;
        let Discovery::Hint(hint) = outcome else {
            self.revoke();
            return false;
        };
        self.discovery = Some(hint);
        self.stage = Stage::Discovered;
        true
    }
    fn capture_discovery(&mut self, key: Key, now: Instant) -> bool {
        if !self.is_current(now) {
            self.revoke();
            return false;
        }
        if self.stage != Stage::Discovered || self.key != Some(key) {
            return false;
        }
        let Some(hint) = self.discovery.take() else {
            self.revoke();
            return false;
        };
        let Some(deadline) = self.file_deadline(now) else {
            self.revoke();
            return false;
        };
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        let open = key.purpose == Purpose::Open;
        let Ok(capture) = Capture::from_hint(&hint, open) else {
            self.revoke();
            return false;
        };
        self.capture = Some(capture);
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        // For Open, the first native event did not authorize any content read.
        self.stage = if open { Stage::Object } else { Stage::Fresh };
        true
    }
    fn existing_review(
        &mut self,
        nonce: u64,
        correlation: CorrelationId,
        deadline: Instant,
    ) -> Option<Review> {
        if !self.parked_protection_current(deadline) {
            self.revoke();
            return None;
        }
        let key = self.key?;
        let spare = self.spare_recoveries();
        let prepared = self.existing.as_mut()?;
        let lineage = self.ordinary.as_mut()?;
        if !prepared.current(lineage, key, deadline, spare) {
            self.revoke();
            return None;
        }
        let body = prepared.body(lineage);
        if Instant::now() >= deadline {
            self.revoke();
            return None;
        }
        self.stamp_review(
            nonce,
            correlation,
            "Confirm update of retained ordinary document",
            body,
            vec![Choice::Cancel, Choice::Confirm],
        )
    }
    fn review(&mut self, nonce: u64, correlation: CorrelationId, now: Instant) -> Option<Review> {
        if !self.is_current(now) {
            self.revoke();
            return None;
        }
        let deadline = self.file_deadline(now)?;
        if Instant::now() >= deadline {
            self.revoke();
            return None;
        }
        if self.stage == Stage::Existing {
            return self.existing_review(nonce, correlation, deadline);
        }
        let capture = self.capture.as_ref()?;
        let matches = if matches!(self.stage, Stage::Object | Stage::Fresh) {
            capture.object_current()
        } else {
            capture.matches_display()
        };
        if !matches.unwrap_or(false) {
            self.revoke();
            return None;
        }
        let mut body = object_text(&capture.display);
        let (message, choices) = match self.stage {
            Stage::Object => {
                body.push_str("\nThe picker was discovery only. Inspect the actual captured object? No file contents have been read yet.");
                (
                    "Confirm captured file before inspection",
                    vec![Choice::Cancel, Choice::Confirm],
                )
            }
            Stage::Bytes => {
                let bytes = self.bytes.as_deref()?;
                body.push_str(
                    "\nReview the captured byte sequence. Disk may have changed since capture.\n",
                );
                body.push_str(&page_text(bytes, self.page, self.bytes_digest?)?);
                let mut choices = vec![Choice::Cancel];
                if self.page > 0 {
                    choices.push(Choice::Previous);
                }
                if self.page + 1 < page_count(bytes) {
                    choices.push(Choice::Next);
                }
                choices.push(Choice::Confirm);
                ("Open exactly these captured bytes?", choices)
            }
            Stage::Fresh => {
                let bytes = self.bytes.as_deref()?;
                let _ = write!(
                    body,
                    "\nCreate one new file. Existing files will not be overwritten.\nPayload: {} bytes; SHA-256: {}",
                    bytes.len(),
                    hex(&self.bytes_digest?)
                );
                (
                    "Confirm actual captured destination",
                    vec![Choice::Cancel, Choice::Confirm],
                )
            }
            _ => return None,
        };
        if Instant::now() >= deadline {
            self.revoke();
            return None;
        }
        self.stamp_review(nonce, correlation, message, body, choices)
    }
    fn stamp_review(
        &mut self,
        nonce: u64,
        correlation: CorrelationId,
        message: &'static str,
        body: String,
        choices: Vec<Choice>,
    ) -> Option<Review> {
        if body.len() > MAX_PAGE_TEXT + 2 * 4096 * 10 + 1024 {
            self.revoke();
            return None;
        }
        let mut presentation = Vec::with_capacity(message.len() + body.len() + choices.len());
        presentation.extend_from_slice(message.as_bytes());
        presentation.push(0);
        presentation.extend_from_slice(body.as_bytes());
        presentation.push(0);
        presentation.extend(choices.iter().map(|c| *c as u8));
        let stamp = self.stamp(nonce, correlation, digest(&presentation))?;
        Some(Review {
            stamp,
            message,
            body,
            choices,
        })
    }
    fn review_drained(&mut self, stamp: Stamp, choice: Choice, now: Instant) -> bool {
        if !self.is_current(now) {
            self.revoke();
        }
        if matches!(self.stage, Stage::Draining | Stage::Fenced) {
            if matches!(
                stamp.stage,
                Stage::Object | Stage::Bytes | Stage::Fresh | Stage::Existing
            ) {
                let _ = self.drain_retired(stamp);
            }
            return false;
        }
        if self.pending != Some(stamp) || self.stage != stamp.stage {
            return false;
        }
        self.pending = None;
        if choice == Choice::Cancel {
            self.revoke();
            return false;
        }
        let Some(deadline) = self.file_deadline(now) else {
            self.revoke();
            return false;
        };
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        if self.stage == Stage::Existing {
            if !self.parked_protection_current(deadline) {
                self.revoke();
                return false;
            }
            let spare = self.spare_recoveries();
            let valid = match (&mut self.existing, &mut self.ordinary) {
                (Some(prepared), Some(lineage)) => {
                    prepared.current(lineage, stamp.key, deadline, spare)
                }
                _ => false,
            };
            if choice != Choice::Confirm || !valid || Instant::now() >= deadline {
                self.revoke();
                return false;
            }
            self.ready = Some(stamp);
            self.stage = Stage::Ready;
            return true;
        }
        let matches = self.capture.as_ref().is_some_and(|c| {
            if matches!(self.stage, Stage::Object | Stage::Fresh) {
                c.object_current()
            } else {
                c.matches_display()
            }
            .unwrap_or(false)
        });
        if !matches || Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        match (self.stage, choice) {
            (Stage::Object, Choice::Confirm) => {
                self.stage = Stage::InspectReady;
                true
            }
            (Stage::Bytes, Choice::Previous) if self.page > 0 => {
                self.page -= 1;
                true
            }
            (Stage::Bytes, Choice::Next)
                if self
                    .bytes
                    .as_ref()
                    .is_some_and(|b| self.page + 1 < page_count(b)) =>
            {
                self.page += 1;
                true
            }
            (Stage::Bytes | Stage::Fresh, Choice::Confirm) => {
                self.ready = Some(stamp);
                self.stage = Stage::Ready;
                true
            }
            _ => {
                self.revoke();
                false
            }
        }
    }
    // Sole content-read entry: separate from the native callback, uses only the
    // retained capture, never caller-provided bytes or paths.
    fn inspect_open(&mut self, key: Key, now: Instant) -> bool {
        if !self.is_current(now) {
            self.revoke();
            return false;
        }
        if self.stage != Stage::InspectReady || self.key != Some(key) {
            return false;
        }
        let Some(deadline) = self.file_deadline(now) else {
            self.revoke();
            return false;
        };
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        let Some(capture) = self.capture.as_mut() else {
            self.revoke();
            return false;
        };
        if !capture.object_current().unwrap_or(false) || Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        self.inspection_reads += 1;
        let Ok(bytes) = capture.read_confirmed(deadline) else {
            self.revoke();
            return false;
        };
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        let bytes_digest = digest(&bytes);
        if Instant::now() >= deadline {
            self.revoke();
            return false;
        }
        self.bytes_digest = Some(bytes_digest);
        self.bytes = Some(bytes);
        self.stage = Stage::Bytes;
        true
    }
    fn take_open(
        &mut self,
        key: Key,
        now: Instant,
        accepts_diagram: impl FnOnce(&str) -> bool,
    ) -> Option<Vec<u8>> {
        if !self.is_current(now) {
            self.revoke();
            return None;
        }
        let deadline = self.file_deadline(now)?;
        if Instant::now() >= deadline {
            self.revoke();
            return None;
        }
        if self.stage != Stage::Ready
            || self.key != Some(key)
            || key.purpose != Purpose::Open
            || !self.is_current(now)
            || !self
                .capture
                .as_ref()
                .is_some_and(|c| c.matches_display().unwrap_or(false))
        {
            return None;
        }
        if !self
            .bytes
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .is_some_and(accepts_diagram)
        {
            self.revoke();
            return None;
        }
        let capture = self.capture.take()?;
        let protected_current = self.parked_protection_current(deadline);
        if let Some(identity) = capture.display.file.filter(|_| protected_current) {
            // A matching live D is the only candidate. Never evict unrelated
            // or mismatched roles; normal Open can still be read-only.
            if let Some(index) = self
                .parked
                .iter()
                .position(|d| d.identity() == Some(identity))
            {
                let spare = self.spare_recoveries();
                let attached = self.bytes.as_deref().is_some_and(|bytes| {
                    let d = &mut self.parked[index];
                    d.observe_inventory(spare, deadline)
                        && d.reattach(key.owner, &capture, bytes, deadline)
                });
                if attached {
                    self.ordinary = Some(self.parked.remove(index));
                }
            }
        }
        let closed = capture.close();
        if !closed {
            self.close_fault = true;
        }
        if !closed || Instant::now() >= deadline || !self.is_current(now) {
            self.revoke();
            self.stage = Stage::Fenced;
            return None;
        }
        self.stage = Stage::Done;
        self.ready = None;
        self.bytes_digest = None;
        self.bytes.take()
    }
    fn take_fresh(&mut self, key: Key, now: Instant) -> Option<FreshWork> {
        if !self.is_current(now) {
            self.revoke();
            return None;
        }
        if self.stage != Stage::Ready
            || self.key != Some(key)
            || key.purpose != Purpose::Fresh
            || !self.is_current(now)
            || !self
                .capture
                .as_ref()
                .is_some_and(|c| c.matches_display().unwrap_or(false))
        {
            return None;
        }
        let stamp = self.ready.take()?;
        let capture = self.capture.take()?;
        let bytes = self.bytes.take()?;
        let payload_digest = self.bytes_digest.take()?;
        self.stage = Stage::Running;
        self.running = Some(stamp);
        Some(FreshWork {
            stamp,
            capture,
            bytes,
            payload_digest,
        })
    }
    // Fixture coordinator rechecks current owner immediately before dispatch.
    // A real worker queue must also bind cancellation and physical retirement.
    fn execute_fresh(
        &mut self,
        work: FreshWork,
        now: Instant,
        after_readback: impl FnOnce(),
    ) -> Option<FreshTerminal> {
        if !self.is_current(now) || self.stage != Stage::Running || self.running != Some(work.stamp)
        {
            let closed = work.capture.close();
            self.revoke();
            if !closed {
                self.close_fault = true;
                self.stage = Stage::Fenced;
            }
            return None;
        }
        if self.issued_fresh.is_some() {
            let _ = work.capture.close();
            self.revoke();
            return None;
        }
        let deadline = self.file_deadline(now)?;
        let (terminal, witness) = work.execute_with_provenance(deadline, after_readback);
        if let Some(stamp) = terminal.stamp {
            self.issued_fresh = Some((stamp, terminal.effect, witness, deadline));
        }
        Some(terminal)
    }
    fn complete_fresh(&mut self, terminal: &mut FreshTerminal, now: Instant) -> bool {
        let Some(stamp) = terminal.stamp.take() else {
            return false;
        };
        let effect = terminal.effect;
        if !self.is_current(now) {
            self.revoke();
            return false;
        }
        if self.stage != Stage::Running || self.running != Some(stamp) {
            return false;
        }
        if !self
            .issued_fresh
            .as_ref()
            .is_some_and(|(actual, outcome, _, _)| *actual == stamp && *outcome == effect)
        {
            return false;
        }
        if self
            .issued_fresh
            .as_ref()
            .is_none_or(|(_, _, _, deadline)| now.max(Instant::now()) >= *deadline)
        {
            self.revoke();
            return false;
        }
        let Some((_, _, witness, _)) = self.issued_fresh.take() else {
            return false;
        };
        self.running = None;
        if effect == Effect::Observed {
            let Some(witness) = witness else {
                self.stage = Stage::Fenced;
                return false;
            };
            let lineage = Lineage::new(witness, stamp);
            if self.ordinary.is_some()
                || self.custody_stats().0 >= MAX_ORDINARY
                || lineage.identity().is_none_or(|identity| {
                    self.parked
                        .iter()
                        .any(|d| d.identity() == Some(identity) || d.protects(identity))
                })
            {
                let _ = lineage.close();
                self.stage = Stage::Fenced;
                return false;
            }
            self.ordinary = Some(lineage);
        } else if let Some(witness) = witness {
            let _ = witness.close();
            self.stage = Stage::Fenced;
            return false;
        }
        self.stage = if effect == Effect::Unknown {
            Stage::Fenced
        } else {
            Stage::Done
        };
        true
    }
}
impl Drop for Machine {
    fn drop(&mut self) {
        // Fallback resource release, never an observed product retirement receipt.
        self.revoke();
        if let Some((_, _, Some(witness), _)) = self.issued_fresh.take() {
            let _ = witness.close();
        }
        if let Some(lineage) = self.ordinary.take() {
            let _ = lineage.close();
        }
        for lineage in self.parked.drain(..) {
            let _ = lineage.close();
        }
    }
}

// Private owner transfer: caller cannot replace the consented payload or stamp
// on execution. The terminal value is produced by consuming this work object.
struct FreshWork {
    stamp: Stamp,
    capture: Capture,
    bytes: Vec<u8>,
    payload_digest: [u8; 32],
}
struct FreshTerminal {
    stamp: Option<Stamp>,
    effect: Effect,
}
impl FreshWork {
    fn execute_with_provenance(
        self,
        deadline: Instant,
        after_readback: impl FnOnce(),
    ) -> (FreshTerminal, Option<CreatedOrdinary>) {
        let (effect, witness) = if digest(&self.bytes) == self.payload_digest {
            self.capture
                .publish_ordinary(&self.bytes, deadline, after_readback)
        } else if self.capture.close() {
            (Effect::RefusedBeforeMutation, None)
        } else {
            (Effect::Unknown, None)
        };
        (
            FreshTerminal {
                stamp: Some(self.stamp),
                effect,
            },
            witness,
        )
    }
}
