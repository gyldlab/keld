//! Private test-only ordinary-file lineage, not a filesystem capability.
//! Only actual observed exclusive creation can mint this witness.
#![forbid(unsafe_code)]
use super::{
    Capture, Effect, Identity, bounded_read_until, entry, err, fresh_with_witness_until, id,
    observed_path, stat, write_all_until,
};
use crate::dialog::b2_candidate::{
    Key, Owner, Purpose, Stamp,
    frame::{self, MAX_FRAME, MAX_PAYLOAD, digest},
};
use rustix::fs::{self as rx, FileType, Mode, OFlags};
use std::{
    fs::File,
    io::{self, Seek, SeekFrom},
    time::Instant,
};

pub(in crate::dialog::b2_candidate) const MAX_RECOVERIES: usize = 64;
pub(in crate::dialog::b2_candidate) const MAX_RETAINED_FRAME_BYTES: usize = 32 * 1024 * 1024;
const MAX_SCAN: usize = 4096;

pub(in crate::dialog::b2_candidate) struct CreatedOrdinary {
    capture: Capture,
    saved: [u8; 32],
}
impl CreatedOrdinary {
    // Visible only to retained.rs, which calls this while the creation
    // witness chain is still live. Open never calls this constructor.
    pub(super) fn from_exclusive(capture: Capture, saved: [u8; 32]) -> Self {
        Self { capture, saved }
    }
    pub(in crate::dialog::b2_candidate) fn close(self) -> bool {
        self.capture.close()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PriorReceipt {
    identity: Identity,
    leaf: String,
    bytes: usize,
    frame_digest: [u8; 32],
    payload_digest: [u8; 32],
    // This is a disposable component observation, not a product P receipt.
    creation: Key,
    revision: u64,
}
struct Prior {
    receipt: PriorReceipt,
    witness: File,
}

pub(in crate::dialog::b2_candidate) struct Lineage {
    created: CreatedOrdinary,
    origin: Stamp,
    attached: Option<Owner>,
    last_owner: Owner,
    priors: Vec<Prior>,
    // Observed unqualified recovery objects are retained read-only; their
    // presence permanently blocks provenance-dependent mutation here.
    ambiguous: Vec<(Identity, File)>,
    inventory_ambiguous: bool,
    retained_bytes: usize,
    revision: u64,
}
fn live(deadline: Instant) -> bool {
    Instant::now() < deadline
}
fn random_nonce() -> io::Result<[u8; 40]> {
    // Closed bounded CSPRNG draw. Reject the entire operation if the tiny
    // rejection-sampling budget is exhausted, never reuse an old nonce.
    let mut random = [0u8; 128];
    getrandom::fill(&mut random).map_err(|_| err("nonce"))?;
    let mut digits = [0u8; 40];
    let mut n = 0;
    for b in random {
        if n == 0 {
            if b >= 252 {
                continue;
            }
            digits[n] = b'1' + b % 9;
        } else {
            if b >= 250 {
                continue;
            }
            digits[n] = b'0' + b % 10;
        }
        n += 1;
        if n == digits.len() {
            return Ok(digits);
        }
    }
    Err(err("nonce rejection budget"))
}
impl Lineage {
    pub(in crate::dialog::b2_candidate) fn new(created: CreatedOrdinary, origin: Stamp) -> Self {
        Self {
            created,
            origin,
            attached: Some(origin.key.owner),
            last_owner: origin.key.owner,
            priors: Vec::new(),
            ambiguous: Vec::new(),
            inventory_ambiguous: false,
            retained_bytes: 0,
            revision: 0,
        }
    }
    pub(in crate::dialog::b2_candidate) fn close(self) -> bool {
        let mut ok = self.created.close();
        for prior in self.priors {
            ok = nix::unistd::close(prior.witness).is_ok() && ok;
        }
        for (_, witness) in self.ambiguous {
            ok = nix::unistd::close(witness).is_ok() && ok;
        }
        ok
    }
    pub(in crate::dialog::b2_candidate) fn attached(&self, owner: Owner) -> bool {
        self.attached == Some(owner)
    }
    pub(in crate::dialog::b2_candidate) fn parked_for(&self, owner: Owner) -> bool {
        self.attached.is_none() && owner.valid()
    }
    pub(in crate::dialog::b2_candidate) fn park(&mut self, owner: Owner) -> bool {
        if !self.attached(owner) {
            return false;
        }
        self.attached = None;
        self.last_owner = owner;
        true
    }
    pub(in crate::dialog::b2_candidate) fn identity(&self) -> Option<Identity> {
        self.created.capture.display.file
    }
    pub(in crate::dialog::b2_candidate) fn stats(&self) -> (usize, usize) {
        (
            self.priors.len() + self.ambiguous.len(),
            self.retained_bytes,
        )
    }
    pub(in crate::dialog::b2_candidate) fn protects(&self, identity: Identity) -> bool {
        self.priors.iter().any(|p| p.receipt.identity == identity)
            || self.ambiguous.iter().any(|(i, _)| *i == identity)
    }
    pub(in crate::dialog::b2_candidate) fn inventory_clear(&self) -> bool {
        !self.inventory_ambiguous
    }
    pub(in crate::dialog::b2_candidate) fn prior_leaves(&self) -> Vec<String> {
        self.priors.iter().map(|p| p.receipt.leaf.clone()).collect()
    }
    pub(in crate::dialog::b2_candidate) fn witness_readonly(&self) -> bool {
        let Some(f) = self.created.capture.file.as_ref() else {
            return false;
        };
        rx::fcntl_getfl(f).is_ok_and(|flags| flags & OFlags::ACCMODE == OFlags::RDONLY)
            && self.priors.iter().all(|p| {
                rx::fcntl_getfl(&p.witness)
                    .is_ok_and(|flags| flags & OFlags::ACCMODE == OFlags::RDONLY)
            })
            && self.ambiguous.iter().all(|(_, f)| {
                rx::fcntl_getfl(f).is_ok_and(|flags| flags & OFlags::ACCMODE == OFlags::RDONLY)
            })
    }
    fn current(&self) -> bool {
        self.created.capture.object_current().unwrap_or(false)
    }
    fn read_current(&mut self, deadline: Instant) -> io::Result<Vec<u8>> {
        let f = self
            .created
            .capture
            .file
            .as_mut()
            .ok_or_else(|| err("ordinary witness"))?;
        bounded_read_until(f, MAX_PAYLOAD, deadline)
    }
    pub(in crate::dialog::b2_candidate) fn prior_current(&mut self, deadline: Instant) -> bool {
        let Some(ordinary) = self.identity() else {
            return false;
        };
        let d = &self.created.capture.dir;
        live(deadline)
            && !self.inventory_ambiguous
            && self.priors.iter_mut().all(|p| {
                let r = &p.receipt;
                live(deadline)
                    && r.identity != ordinary
                    && entry(d, &r.leaf).is_ok_and(|s| id(&s) == r.identity)
                    && stat(&p.witness).is_ok_and(|s| {
                        id(&s) == r.identity
                            && FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
                    })
                    && bounded_read_until(&mut p.witness, MAX_FRAME, deadline)
                        .is_ok_and(|b| b.len() == r.bytes && digest(&b) == r.frame_digest)
                    && entry(d, &r.leaf).is_ok_and(|s| id(&s) == r.identity)
            })
            && live(deadline)
    }
    // Parked lineages retain their protection obligations. A cached flag
    // is not an observation of current protected objects or their receipts.
    pub(in crate::dialog::b2_candidate) fn protection_current(
        &mut self,
        spare: usize,
        deadline: Instant,
    ) -> bool {
        live(deadline)
            && self.current()
            && self.witness_readonly()
            && self.observe_inventory(spare, deadline)
            && self.prior_current(deadline)
            && self.current()
            && live(deadline)
    }
    // Bounded retained-parent inventory. Do not read unknown payloads or
    // guess their role from content. Any unverified derivative candidate
    // blocks mutation, even when its read-only witness can be retained.
    // This fixture uses a deliberately narrow ASCII base; full original
    // backup grammar/normalization policy remains a production gate.
    pub(in crate::dialog::b2_candidate) fn observe_inventory(
        &mut self,
        spare: usize,
        deadline: Instant,
    ) -> bool {
        if self.inventory_ambiguous || !live(deadline) || !self.current() {
            return false;
        }
        let c = &self.created.capture;
        if !c.display.leaf.is_ascii() {
            self.inventory_ambiguous = true;
            return false;
        }
        let prefix = format!(".${}_", c.display.leaf).to_ascii_lowercase();
        let backup = format!("{}.bak", c.display.leaf).to_ascii_lowercase();
        let Ok(mut entries) = rx::Dir::read_from(&c.dir) else {
            self.inventory_ambiguous = true;
            return false;
        };
        let mut scanned = 0usize;
        let mut candidates = 0usize;
        let mut available = spare;
        let mut clear = true;
        for result in &mut entries {
            scanned += 1;
            if scanned > MAX_SCAN || !live(deadline) {
                clear = false;
                break;
            }
            let Ok(item) = result else {
                clear = false;
                break;
            };
            let Ok(name) = item.file_name().to_str() else {
                clear = false;
                break;
            };
            let lower = name.to_ascii_lowercase();
            if !(lower.starts_with(&prefix) || lower == backup) {
                continue;
            }
            candidates += 1;
            if candidates > MAX_RECOVERIES {
                clear = false;
                break;
            }
            if let Some(prior) = self.priors.iter().find(|p| p.receipt.leaf == name)
                && entry(&c.dir, name).is_ok_and(|s| id(&s) == prior.receipt.identity)
            {
                continue;
            }
            // Keep the original protected witness, and observe the
            // substituted candidate as ambiguous if capacity permits.
            clear = false;
            if available == 0 || !super::super::frame::valid_leaf(name) {
                continue;
            }
            let Ok(f) = super::exact_file(&c.dir, name) else {
                continue;
            };
            let identity = stat(&f).ok().map(|s| id(&s));
            if let Some(identity) = identity.filter(|identity| {
                Some(*identity) != c.display.file
                    && !self.priors.iter().any(|p| p.receipt.identity == *identity)
                    && !self.ambiguous.iter().any(|(i, _)| i == identity)
            }) {
                self.ambiguous.push((identity, f));
                available -= 1;
            } else {
                let _ = nix::unistd::close(f);
            }
        }
        // The safe directory iterator owns its temporary enumeration FD;
        // the independent physical census remains a production gate.
        drop(entries);
        if !clear {
            self.inventory_ambiguous = true;
        }
        clear && self.current() && live(deadline)
    }

    // Only after actual native Open byte confirmation. No new provenance is
    // minted and no pathname is used to rediscover a lost witness.
    pub(in crate::dialog::b2_candidate) fn reattach(
        &mut self,
        owner: Owner,
        opened: &Capture,
        bytes: &[u8],
        deadline: Instant,
    ) -> bool {
        let a = &self.created.capture.display;
        let b = &opened.display;
        if !self.parked_for(owner)
            || owner.generation == self.last_owner.generation
            || self.identity().is_none()
            || a.parent != b.parent
            || a.leaf != b.leaf
            || a.file != b.file
            || a.parent_path != b.parent_path
            || a.file_path != b.file_path
            || !opened.object_current().unwrap_or(false)
            || !self.current()
            || digest(bytes) != self.created.saved
            || !live(deadline)
            || !self.read_current(deadline).is_ok_and(|old| old == bytes)
            || !self.prior_current(deadline)
            || !self.current()
        {
            return false;
        }
        self.attached = Some(owner);
        self.last_owner = owner;
        true
    }
    pub(in crate::dialog::b2_candidate) fn prepare(
        &mut self,
        key: Key,
        next: Vec<u8>,
        deadline: Instant,
        spare_recoveries: usize,
        spare_bytes: usize,
        accepts_diagram: impl Fn(&str) -> bool,
    ) -> Result<PreparedExisting, Effect> {
        // The coordinator minted this absolute effect deadline before
        // inventory/custody checks. Nested helpers never renew it.
        let end = deadline;
        if key.purpose != Purpose::Existing
            || !self.attached(key.owner)
            || !self.current()
            || !self.witness_readonly()
            || next.is_empty()
            || next.len() > MAX_PAYLOAD
            || !std::str::from_utf8(&next).is_ok_and(&accepts_diagram)
            || spare_recoveries == 0
            || self.priors.len() >= MAX_RECOVERIES
            || !self.observe_inventory(spare_recoveries, end)
            || !self.prior_current(end)
        {
            return Err(Effect::RefusedBeforeMutation);
        }
        let old = self
            .read_current(end)
            .map_err(|_| Effect::RefusedBeforeMutation)?;
        if digest(&old) != self.created.saved
            || !std::str::from_utf8(&old).is_ok_and(&accepts_diagram)
            || !self.current()
            || !live(end)
        {
            return Err(Effect::RefusedBeforeMutation);
        }
        let c = &self.created.capture;
        let ordinary = c.display.file.ok_or(Effect::RefusedBeforeMutation)?;
        // A Save-specific candidate is captured relative to the retained
        // parent before consent. It must be the still-held ordinary object.
        let mut target = File::from(
            rx::openat(
                &c.dir,
                &c.display.leaf,
                OFlags::RDWR | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|_| Effect::RefusedBeforeMutation)?,
        );
        let target_ok = stat(&target).is_ok_and(|s| {
            id(&s) == ordinary
                && s.st_nlink == 1
                && FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
        }) && bounded_read_until(&mut target, MAX_PAYLOAD, end)
            .is_ok_and(|b| b == old)
            && self.current()
            && live(end);
        if !target_ok {
            return Err(if nix::unistd::close(target).is_ok() {
                Effect::RefusedBeforeMutation
            } else {
                Effect::Unknown
            });
        }
        let parent = c.display.parent;
        let prepared = self.publish_prior(key, &old, ordinary, spare_bytes, end, &accepts_diagram);
        match prepared {
            Ok(prior) if live(end) && self.current() => Ok(PreparedExisting {
                key,
                target,
                old,
                next,
                prior,
                ordinary,
                parent,
                deadline: end,
            }),
            Ok(_) => {
                let _ = nix::unistd::close(target);
                Err(Effect::Unknown)
            }
            Err(effect) => Err(if nix::unistd::close(target).is_ok() {
                effect
            } else {
                Effect::Unknown
            }),
        }
    }
    fn publish_prior(
        &mut self,
        key: Key,
        old: &[u8],
        ordinary: Identity,
        spare_bytes: usize,
        end: Instant,
        accepts_diagram: &impl Fn(&str) -> bool,
    ) -> Result<PriorReceipt, Effect> {
        let c = &self.created.capture;
        let revision = self
            .revision
            .checked_add(1)
            .ok_or(Effect::RefusedBeforeMutation)?;
        let nonce = random_nonce().map_err(|_| Effect::RefusedBeforeMutation)?;
        let meta = frame::Meta {
            base: &c.display.leaf,
            nonce,
            generation: key.owner.generation,
            operation: key.operation,
            revision,
        };
        let leaf =
            frame::derivative_name(meta.base, &meta.nonce).ok_or(Effect::RefusedBeforeMutation)?;
        let framed =
            frame::encode(meta, old, accepts_diagram).ok_or(Effect::RefusedBeforeMutation)?;
        let total = self
            .retained_bytes
            .checked_add(framed.len())
            .ok_or(Effect::RefusedBeforeMutation)?;
        if total > MAX_RETAINED_FRAME_BYTES || framed.len() > spare_bytes || !live(end) {
            return Err(Effect::RefusedBeforeMutation);
        }
        let witness = fresh_with_witness_until(&c.dir, &leaf, &framed, MAX_FRAME, end, || {})?;
        let valid = stat(&witness).ok().map(|s| id(&s)).filter(|identity| {
            *identity != ordinary && !self.priors.iter().any(|p| p.receipt.identity == *identity)
        });
        let Some(identity) = valid else {
            let _ = nix::unistd::close(witness);
            return Err(Effect::Unknown);
        };
        let receipt = PriorReceipt {
            identity,
            leaf,
            bytes: framed.len(),
            frame_digest: digest(&framed),
            payload_digest: digest(old),
            creation: key,
            revision,
        };
        self.priors.push(Prior {
            receipt: receipt.clone(),
            witness,
        });
        self.revision = revision;
        self.retained_bytes = total;
        Ok(receipt)
    }
}

pub(in crate::dialog::b2_candidate) struct PreparedExisting {
    key: Key,
    target: File,
    old: Vec<u8>,
    next: Vec<u8>,
    prior: PriorReceipt,
    ordinary: Identity,
    parent: Identity,
    deadline: Instant,
}
impl PreparedExisting {
    pub(in crate::dialog::b2_candidate) fn deadline(&self) -> Instant {
        self.deadline
    }
    pub(in crate::dialog::b2_candidate) fn close(self) -> bool {
        nix::unistd::close(self.target).is_ok()
    }
    pub(in crate::dialog::b2_candidate) fn body(&self, lineage: &Lineage) -> String {
        use crate::dialog::b2_candidate::{escaped, hex, object_text};
        format!(
            "{}\nUpdate only this retained ordinary object. An interrupted in-place Save may leave the ordinary document incomplete. Its last verified prior bytes are in a separate recovery copy. An external hard link to the ordinary object may observe this update. Independent recovery copies are retained, but an external writer can still change or delete them.\nOld: {} bytes, SHA-256 {}\nNew: {} bytes, SHA-256 {}\nIndependent prior: {}\nDevice {} inode {}\nFrame SHA-256 {}\nComponent receipt only; no production authority.",
            object_text(&lineage.created.capture.display),
            self.old.len(),
            hex(&digest(&self.old)),
            self.next.len(),
            hex(&digest(&self.next)),
            escaped(&self.prior.leaf),
            self.prior.identity.device,
            self.prior.identity.inode,
            hex(&self.prior.frame_digest)
        )
    }
    pub(in crate::dialog::b2_candidate) fn current(
        &mut self,
        lineage: &mut Lineage,
        key: Key,
        deadline: Instant,
        spare: usize,
    ) -> bool {
        live(deadline)
            && self.key == key
            && lineage.attached(key.owner)
            && lineage.identity() == Some(self.ordinary)
            && lineage.created.capture.display.parent == self.parent
            && lineage.current()
            && lineage.witness_readonly()
            && lineage
                .priors
                .last()
                .is_some_and(|p| p.receipt == self.prior)
            && self.prior.identity != self.ordinary
            && self.prior.payload_digest == digest(&self.old)
            && lineage.observe_inventory(spare, deadline)
            && lineage.prior_current(deadline)
            && stat(&self.target).is_ok_and(|s| {
                id(&s) == self.ordinary
                    && s.st_nlink == 1
                    && FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
            })
            && observed_path(&self.target).ok() == lineage.created.capture.display.file_path
            && bounded_read_until(&mut self.target, MAX_PAYLOAD, deadline)
                .is_ok_and(|b| b == self.old)
            && lineage.current()
            && live(deadline)
    }
    pub(in crate::dialog::b2_candidate) fn execute(
        mut self,
        lineage: &mut Lineage,
        key: Key,
        deadline: Instant,
        spare: usize,
        after_check: impl FnOnce(),
        inject_partial: bool,
    ) -> Effect {
        let end = deadline;
        if !self.current(lineage, key, end, spare) {
            return if self.close() {
                Effect::RefusedBeforeMutation
            } else {
                Effect::Unknown
            };
        }
        // This fixture hook models an external same-UID namespace change
        // after the last observation. No new production authority is selected.
        after_check();
        if !live(end) {
            return if self.close() {
                Effect::RefusedBeforeMutation
            } else {
                Effect::Unknown
            };
        }
        let written = (|| -> io::Result<()> {
            if !live(end) {
                return Err(err("deadline before effect"));
            }
            self.target.set_len(0)?;
            if !live(end) {
                return Err(err("deadline after truncate"));
            }
            self.target.seek(SeekFrom::Start(0))?;
            if !live(end) {
                return Err(err("deadline after seek"));
            }
            if inject_partial {
                write_all_until(&mut self.target, &self.next[..self.next.len() / 2], end)?;
                return Err(err("injected partial write"));
            }
            for chunk in self.next.chunks(64 * 1024) {
                write_all_until(&mut self.target, chunk, end)?;
            }
            if !live(end) {
                return Err(err("deadline before sync"));
            }
            self.target.sync_all()?;
            if bounded_read_until(&mut self.target, MAX_PAYLOAD, end)? != self.next {
                return Err(err("readback"));
            }
            if !live(end) {
                return Err(err("deadline before directory sync"));
            }
            rx::fsync(&lineage.created.capture.dir)?;
            if !live(end) {
                return Err(err("deadline after directory sync"));
            }
            Ok(())
        })();
        let closed = nix::unistd::close(self.target).is_ok();
        // Reobserve the exact retained ordinary witness after writer close;
        // verify every independent prior. No ambient path reopen.
        let c = &mut lineage.created.capture;
        let new_length = c
            .file
            .as_ref()
            .and_then(|f| stat(f).ok())
            .and_then(|s| u64::try_from(s.st_size).ok());
        if written.is_err() || !closed || !live(end) || new_length != Some(self.next.len() as u64) {
            return Effect::Unknown;
        }
        // Fresh-created ordinary mode/owner must remain unchanged in this
        // narrow candidate. No restoration of OS-cleared metadata.
        c.display.length = new_length;
        if !lineage.current()
            || !lineage.read_current(end).is_ok_and(|b| b == self.next)
            || !lineage.observe_inventory(spare, end)
            || !lineage.prior_current(end)
            || !lineage.current()
            || !live(end)
        {
            return Effect::Unknown;
        }
        lineage.created.saved = digest(&self.next);
        Effect::Observed
    }
}
