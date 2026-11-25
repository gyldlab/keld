//! Private retained-object component. Only the test-only owner model calls it.
#![forbid(unsafe_code)]
use super::frame::{MAX_FRAME, MAX_PAYLOAD, digest, valid_leaf};
use rustix::fs::{self as rx, AtFlags, CWD, FileType, Mode, OFlags};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    os::fd::{AsFd, OwnedFd},
    path::Path,
    time::{Duration, Instant},
};

#[path = "ordinary.rs"]
mod ordinary;
pub(super) use ordinary::{
    CreatedOrdinary, Lineage, MAX_RECOVERIES, MAX_RETAINED_FRAME_BYTES, PreparedExisting,
};

fn err(detail: &str) -> io::Error {
    io::Error::other(detail)
}
fn stat(f: &impl AsFd) -> io::Result<rx::Stat> {
    Ok(rx::fstat(f)?)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Identity {
    pub device: u64,
    pub inode: u64,
}
fn id(s: &rx::Stat) -> Identity {
    Identity {
        device: i64::from(s.st_dev).cast_unsigned(),
        inode: s.st_ino,
    }
}
fn observed_path(f: &impl AsFd) -> io::Result<String> {
    let p = rx::getpath(f)?
        .into_string()
        .map_err(|_| err("non-UTF-8 path"))?;
    if p.len() > 4096 || !p.starts_with('/') || p.contains('\0') {
        return Err(err("path"));
    }
    Ok(p)
}

fn local_apfs(f: &impl AsFd) -> io::Result<()> {
    let s = rx::fstatfs(f)?;
    let name: Vec<u8> = s
        .f_fstypename
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c.cast_unsigned())
        .collect();
    // Darwin sys/mount.h MNT_LOCAL. Exact flag and API require native review.
    if name != b"apfs" || s.f_flags & 0x1000 == 0 {
        return Err(err("unsupported volume"));
    }
    Ok(())
}

fn open_dir(path: &Path) -> io::Result<OwnedFd> {
    let d = rx::openat(
        CWD,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW_ANY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    if FileType::from_raw_mode(stat(&d)?.st_mode) != FileType::Directory {
        return Err(err("not directory"));
    }
    local_apfs(&d)?;
    Ok(d)
}

fn entry(d: &OwnedFd, leaf: &str) -> io::Result<rx::Stat> {
    Ok(rx::statat(d, leaf, AtFlags::SYMLINK_NOFOLLOW)?)
}

fn exact_file(d: &OwnedFd, leaf: &str) -> io::Result<File> {
    let before = entry(d, leaf)?;
    if FileType::from_raw_mode(before.st_mode) != FileType::RegularFile {
        return Err(err("not regular"));
    }
    let f = File::from(rx::openat(
        d,
        leaf,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let after = stat(&f)?;
    if id(&before) != id(&after)
        || FileType::from_raw_mode(after.st_mode) != FileType::RegularFile
        || after.st_dev != stat(d)?.st_dev
    {
        return Err(err("object changed"));
    }
    Ok(f)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ObjectDisplay {
    pub parent: Identity,
    pub parent_path: String,
    pub leaf: String,
    pub parent_uid: u32,
    pub parent_gid: u32,
    pub parent_mode: u32,
    pub file_owner: Option<(u32, u32, u32)>,
    pub file: Option<Identity>,
    pub file_path: Option<String>,
    pub length: Option<u64>,
}

pub(super) struct Capture {
    dir: OwnedFd,
    file: Option<File>,
    pub display: ObjectDisplay,
}
impl Capture {
    // The hint is only a location for provisional acquisition. The actual
    // object identity is displayed separately; no original-picker identity claim.
    pub(super) fn from_hint(hint: &Path, open: bool) -> io::Result<Self> {
        let spelling = hint.to_str().ok_or_else(|| err("hint encoding"))?;
        if spelling.len() > 4096
            || !spelling.starts_with('/')
            || spelling.contains('\\')
            || spelling
                .split('/')
                .skip(1)
                .any(|x| x.is_empty() || x == "." || x == "..")
        {
            return Err(err("invalid hint"));
        }
        let leaf = hint
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| valid_leaf(n))
            .ok_or_else(|| err("leaf"))?;
        // Candidate deliberately restricts the fixture to ordinary draw.io documents.
        // Production reviewed namespace policy (bundle, profile, aliases) is not implemented.
        if leaf.starts_with('.') || !leaf.ends_with(".drawio") {
            return Err(err("ordinary document only"));
        }
        let d = open_dir(hint.parent().ok_or_else(|| err("parent"))?)?;
        let file = if open {
            Some(exact_file(&d, leaf)?)
        } else {
            match rx::statat(&d, leaf, AtFlags::SYMLINK_NOFOLLOW) {
                Err(rustix::io::Errno::NOENT) => None,
                _ => return Err(err("occupied or uncertain")),
            }
        };
        let (file_id, file_path, length, file_owner) = if let Some(f) = &file {
            let s = stat(f)?;
            let length = u64::try_from(s.st_size).map_err(|_| err("size"))?;
            if length > MAX_PAYLOAD as u64 || s.st_nlink != 1 {
                return Err(err("size or alias"));
            }
            (
                Some(id(&s)),
                Some(observed_path(f)?),
                Some(length),
                Some((s.st_uid, s.st_gid, u32::from(s.st_mode))),
            )
        } else {
            (None, None, None, None)
        };
        let parent = stat(&d)?;
        let display = ObjectDisplay {
            parent: id(&parent),
            parent_path: observed_path(&d)?,
            parent_uid: parent.st_uid,
            parent_gid: parent.st_gid,
            parent_mode: u32::from(parent.st_mode),
            leaf: leaf.into(),
            file: file_id,
            file_path,
            length,
            file_owner,
        };
        let value = Self {
            dir: d,
            file,
            display,
        };
        if !value.object_current()? {
            return Err(err("capture changed"));
        }
        Ok(value)
    }

    pub(super) fn matches_display(&self) -> io::Result<bool> {
        if self.display.parent != id(&stat(&self.dir)?)
            || self.display.parent_path != observed_path(&self.dir)?
        {
            return Ok(false);
        }
        if let Some(f) = &self.file {
            let opened = stat(f)?;
            let named = entry(&self.dir, &self.display.leaf)?;
            return Ok(self.display.file == Some(id(&opened))
                && FileType::from_raw_mode(opened.st_mode) == FileType::RegularFile
                && opened.st_nlink == 1
                && named.st_nlink == 1
                && self.display.file_path.as_deref() == Some(observed_path(f)?.as_str())
                && self.display.file == Some(id(&named)));
        }
        Ok(matches!(
            rx::statat(&self.dir, &self.display.leaf, AtFlags::SYMLINK_NOFOLLOW),
            Err(rustix::io::Errno::NOENT)
        ))
    }

    // W9: metadata-only object consent is invalidated by an observed change
    // before or during inspection. Final byte confirmation separately binds the
    // immutable buffer, not a new content read.
    pub(super) fn object_current(&self) -> io::Result<bool> {
        if !self.matches_display()? {
            return Ok(false);
        }
        let parent = stat(&self.dir)?;
        if (parent.st_uid, parent.st_gid, u32::from(parent.st_mode))
            != (
                self.display.parent_uid,
                self.display.parent_gid,
                self.display.parent_mode,
            )
        {
            return Ok(false);
        }
        if let Some(f) = &self.file {
            let s = stat(f)?;
            return Ok(
                self.display.file_owner == Some((s.st_uid, s.st_gid, u32::from(s.st_mode)))
                    && self.display.length == u64::try_from(s.st_size).ok(),
            );
        }
        Ok(true)
    }

    // Called only in the separately authorized inspection-ready state.
    pub(super) fn read_confirmed(&mut self, deadline: Instant) -> io::Result<Vec<u8>> {
        check_deadline(deadline)?;
        if !self.object_current()? {
            return Err(err("object changed"));
        }
        let f = self.file.as_mut().ok_or_else(|| err("no file"))?;
        let bytes = bounded_read_until(f, MAX_PAYLOAD, deadline)?;
        if !self.object_current()? {
            return Err(err("object changed during read"));
        }
        check_deadline(deadline)?;
        Ok(bytes)
    }

    pub(super) fn close(self) -> bool {
        let Self { dir, file, .. } = self;
        // Both owned handles are consumed, even if the first close fails.
        let file_closed = file.is_none_or(|f| nix::unistd::close(f).is_ok());
        let dir_closed = nix::unistd::close(dir).is_ok();
        file_closed && dir_closed
    }

    pub(super) fn publish_fresh(self, bytes: &[u8]) -> Effect {
        self.publish_fresh_fixture_with_hook(bytes, || {})
    }

    pub(super) fn publish_fresh_fixture_with_hook(
        self,
        bytes: &[u8],
        after_readback: impl FnOnce(),
    ) -> Effect {
        let mut result = if self.file.is_some()
            || bytes.is_empty()
            || bytes.len() > MAX_PAYLOAD
            || !self.object_current().unwrap_or(false)
        {
            Effect::RefusedBeforeMutation
        } else {
            fresh_with_hook(
                &self.dir,
                &self.display.leaf,
                bytes,
                MAX_PAYLOAD,
                after_readback,
            )
        };
        if result == Effect::Observed
            && observed_path(&self.dir).ok().as_deref() != Some(self.display.parent_path.as_str())
        {
            result = Effect::Unknown;
        }
        if !self.close() {
            return Effect::Unknown;
        }
        result
    }

    // The sole mint of continuous ordinary provenance: successful exclusive
    // creation, all effect checks, and a read-only witness held before the
    // creating descriptor chain is released.
    pub(super) fn publish_ordinary(
        mut self,
        bytes: &[u8],
        deadline: Instant,
        after_readback: impl FnOnce(),
    ) -> (Effect, Option<CreatedOrdinary>) {
        if self.file.is_some()
            || bytes.is_empty()
            || bytes.len() > MAX_PAYLOAD
            || !self.object_current().unwrap_or(false)
        {
            return (
                if self.close() {
                    Effect::RefusedBeforeMutation
                } else {
                    Effect::Unknown
                },
                None,
            );
        }
        let f = match fresh_with_witness_until(
            &self.dir,
            &self.display.leaf,
            bytes,
            MAX_PAYLOAD,
            deadline,
            after_readback,
        ) {
            Ok(f) => f,
            Err(effect) => {
                return (
                    if self.close() {
                        effect
                    } else {
                        Effect::Unknown
                    },
                    None,
                );
            }
        };
        let facts = (|| -> io::Result<_> {
            let s = stat(&f)?;
            let n = u64::try_from(s.st_size).map_err(|_| err("length"))?;
            Ok((
                id(&s),
                observed_path(&f)?,
                n,
                (s.st_uid, s.st_gid, u32::from(s.st_mode)),
            ))
        })();
        let Ok((identity, path, length, ownership)) = facts else {
            let _ = nix::unistd::close(f);
            let _ = self.close();
            return (Effect::Unknown, None);
        };
        self.display.file = Some(identity);
        self.display.file_path = Some(path);
        self.display.length = Some(length);
        self.display.file_owner = Some(ownership);
        self.file = Some(f);
        if !self.object_current().unwrap_or(false) || Instant::now() >= deadline {
            let _ = self.close();
            return (Effect::Unknown, None);
        }
        (
            Effect::Observed,
            Some(CreatedOrdinary::from_exclusive(self, digest(bytes))),
        )
    }

    // For the exact approved-frame fixture only; not a production derivative grant.
    pub(super) fn publish_frame_fixture(
        &self,
        leaf: &str,
        frame: &[u8],
        accepts_diagram: impl FnOnce(&str) -> bool,
    ) -> Effect {
        if self.file.is_none()
            || !self.matches_display().unwrap_or(false)
            || super::frame::decode(frame, &self.display.leaf, leaf, accepts_diagram).is_none()
        {
            return Effect::RefusedBeforeMutation;
        }
        fresh(&self.dir, leaf, frame, MAX_FRAME)
    }
}

fn check_deadline(deadline: Instant) -> io::Result<()> {
    if Instant::now() < deadline {
        Ok(())
    } else {
        Err(err("deadline"))
    }
}

fn write_all_until(writer: &mut impl Write, mut bytes: &[u8], deadline: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        check_deadline(deadline)?;
        match writer.write(bytes) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
            Ok(n) => {
                check_deadline(deadline)?;
                bytes = bytes.get(n..).ok_or_else(|| err("write count"))?;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    check_deadline(deadline)
}

fn bounded_read_until(f: &mut File, limit: usize, deadline: Instant) -> io::Result<Vec<u8>> {
    check_deadline(deadline)?;
    let a = stat(f)?;
    check_deadline(deadline)?;
    if usize::try_from(a.st_size).map_or(true, |size| size > limit) {
        return Err(err("size"));
    }
    f.seek(SeekFrom::Start(0))?;
    check_deadline(deadline)?;
    let mut out = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    let bound = limit.checked_add(1).ok_or_else(|| err("size overflow"))?;
    loop {
        check_deadline(deadline)?;
        let remaining = bound.saturating_sub(out.len());
        if remaining == 0 {
            return Err(err("size"));
        }
        let amount = remaining.min(chunk.len());
        let n = f.read(&mut chunk[..amount])?;
        check_deadline(deadline)?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&chunk[..n]);
        if out.len() > limit {
            return Err(err("size"));
        }
    }
    let b = stat(f)?;
    check_deadline(deadline)?;
    if usize::try_from(b.st_size) != Ok(out.len())
        || a.st_size != b.st_size
        || a.st_mtime != b.st_mtime
        || a.st_mtime_nsec != b.st_mtime_nsec
        || a.st_ctime != b.st_ctime
        || a.st_ctime_nsec != b.st_ctime_nsec
    {
        return Err(err("changed read"));
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    RefusedBeforeMutation,
    Observed,
    Unknown,
}

fn fresh(d: &OwnedFd, leaf: &str, bytes: &[u8], limit: usize) -> Effect {
    fresh_with_hook(d, leaf, bytes, limit, || {})
}

fn fresh_with_hook(
    d: &OwnedFd,
    leaf: &str,
    bytes: &[u8],
    limit: usize,
    after_readback: impl FnOnce(),
) -> Effect {
    match fresh_with_witness(d, leaf, bytes, limit, after_readback) {
        Ok(f) => {
            if nix::unistd::close(f).is_ok() {
                Effect::Observed
            } else {
                Effect::Unknown
            }
        }
        Err(effect) => effect,
    }
}

// Do not reconstruct provenance from a pathname or an inode value after the
// creating FD closes. Acquire the read-only witness while the original object
// is still held by the temporary duplicate, compare identity and exact bytes,
// then observe close of both writable references before handing it over.
fn fresh_with_witness(
    d: &OwnedFd,
    leaf: &str,
    bytes: &[u8],
    limit: usize,
    after_readback: impl FnOnce(),
) -> Result<File, Effect> {
    fresh_with_witness_until(
        d,
        leaf,
        bytes,
        limit,
        Instant::now() + Duration::from_secs(5),
        after_readback,
    )
}

fn fresh_with_witness_until(
    d: &OwnedFd,
    leaf: &str,
    bytes: &[u8],
    limit: usize,
    deadline: Instant,
    after_readback: impl FnOnce(),
) -> Result<File, Effect> {
    if !valid_leaf(leaf) || bytes.is_empty() || bytes.len() > limit || Instant::now() >= deadline {
        return Err(Effect::RefusedBeforeMutation);
    }
    let mut f = match rx::openat(
        d,
        leaf,
        OFlags::RDWR
            | OFlags::CREATE
            | OFlags::EXCL
            | OFlags::NOFOLLOW
            | OFlags::CLOEXEC
            | OFlags::NONBLOCK,
        Mode::from_raw_mode(0o600),
    ) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::EXIST) => return Err(Effect::RefusedBeforeMutation),
        Err(_) => return Err(Effect::Unknown),
    };
    let mut witness = None;
    let checked = (|| -> io::Result<Identity> {
        let s = stat(&f)?;
        if FileType::from_raw_mode(s.st_mode) != FileType::RegularFile
            || s.st_dev != stat(d)?.st_dev
            || s.st_nlink != 1
        {
            return Err(err("object"));
        }
        for chunk in bytes.chunks(64 * 1024) {
            write_all_until(&mut f, chunk, deadline)?;
        }
        check_deadline(deadline)?;
        f.sync_all()?;
        check_deadline(deadline)?;
        let read = bounded_read_until(&mut f, limit, deadline)?;
        if read != bytes || digest(&read) != digest(bytes) {
            return Err(err("readback"));
        }
        after_readback();
        check_deadline(deadline)?;
        rx::fsync(d)?;
        check_deadline(deadline)?;
        let current = id(&stat(&f)?);
        if current != id(&entry(d, leaf)?) {
            return Err(err("entry changed"));
        }
        witness = Some(rustix::io::fcntl_dupfd_cloexec(&f, 0)?);
        Ok(current)
    })();
    let writer_closed = nix::unistd::close(f).is_ok();
    let Some(witness) = witness else {
        return Err(Effect::Unknown);
    };
    let mut witness = File::from(witness);
    let exact_entry = |f: &File, expected: Identity| {
        stat(f).is_ok_and(|s| {
            id(&s) == expected
                && s.st_nlink == 1
                && FileType::from_raw_mode(s.st_mode) == FileType::RegularFile
        }) && entry(d, leaf).is_ok_and(|s| id(&s) == expected && s.st_nlink == 1)
    };
    let mut retained = None;
    let identity_ok = checked.as_ref().is_ok_and(|&expected| {
        if !writer_closed
            || !exact_entry(&witness, expected)
            || !bounded_read_until(&mut witness, limit, deadline).is_ok_and(|b| b == bytes)
            || !exact_entry(&witness, expected)
        {
            return false;
        }
        let Ok(mut ro) = exact_file(d, leaf) else {
            return false;
        };
        if !exact_entry(&ro, expected)
            || !bounded_read_until(&mut ro, limit, deadline).is_ok_and(|b| b == bytes)
            || !exact_entry(&ro, expected)
        {
            let _ = nix::unistd::close(ro);
            return false;
        }
        retained = Some(ro);
        true
    });
    let witness_closed = nix::unistd::close(witness).is_ok();
    if writer_closed && identity_ok && witness_closed {
        if let Some(mut ro) = retained {
            let final_ok = checked.is_ok_and(|identity| {
                exact_entry(&ro, identity)
                    && bounded_read_until(&mut ro, limit, deadline).is_ok_and(|b| b == bytes)
                    && exact_entry(&ro, identity)
                    && Instant::now() < deadline
            });
            if final_ok {
                return Ok(ro);
            }
            let _ = nix::unistd::close(ro);
        }
    } else if let Some(ro) = retained {
        let _ = nix::unistd::close(ro);
    }
    Err(Effect::Unknown)
}
