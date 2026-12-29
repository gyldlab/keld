//! The bytes of one verified response, held in pages of their own.
//!
//! A heap block the size of a script stays charged to the process after it is
//! freed: the system allocator hands such pages back only later, and on a
//! system that is not short of memory it may keep them. `munmap` returns a
//! private anonymous mapping at once, so loading a page does not leave its
//! largest files behind in the Host.

use std::cell::Cell;
use std::ffi::c_void;
use std::num::NonZeroUsize;
use std::ptr::NonNull;

use block2::RcBlock;
use nix::sys::mman::{MapFlags, ProtFlags, mmap_anonymous, munmap};
use objc2::AnyThread as _;
use objc2::rc::Retained;
use objc2_foundation::NSData;

/// Exactly `len` bytes owned by this value. An empty body maps nothing.
pub(super) struct ResponseBody {
    start: NonNull<u8>,
    len: usize,
}

// SAFETY: the value is the only owner of its mapping and holds nothing bound
// to a thread; the reader thread fills it and the UI thread hands it on.
unsafe impl Send for ResponseBody {}

impl ResponseBody {
    /// `len` zero bytes, or `None` when the system refuses the mapping.
    pub(super) fn zeroed(len: usize) -> Option<Self> {
        let Some(mapped) = NonZeroUsize::new(len) else {
            return Some(Self {
                start: NonNull::dangling(),
                len: 0,
            });
        };
        // SAFETY: a new private anonymous mapping at an address the kernel
        // picks; it replaces and aliases nothing.
        let start = unsafe {
            mmap_anonymous(
                None,
                mapped,
                ProtFlags::PROT_READ | ProtFlags::PROT_WRITE,
                MapFlags::MAP_PRIVATE,
            )
        }
        .ok()?;
        Some(Self {
            start: start.cast(),
            len,
        })
    }

    pub(super) const fn len(&self) -> usize {
        self.len
    }

    #[cfg(any(test, all(feature = "profile-test-hooks", debug_assertions)))]
    pub(super) fn as_slice(&self) -> &[u8] {
        // SAFETY: as in `as_mut_slice`, shared.
        unsafe { std::slice::from_raw_parts(self.start.as_ptr(), self.len) }
    }

    pub(super) fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `start` is valid for `len` initialised bytes: the live
        // zero-filled mapping from `zeroed`, or dangling with a length of 0.
        // `&mut self` is the only access.
        unsafe { std::slice::from_raw_parts_mut(self.start.as_ptr(), self.len) }
    }

    /// One immutable `NSData` over the same pages, without a copy. The pages
    /// are unmapped when the last holder releases the data.
    pub(super) fn into_ns_data(self) -> Retained<NSData> {
        if self.len == 0 {
            return NSData::new();
        }
        let (start, len) = (self.start.cast::<c_void>(), self.len);
        let owner = Cell::new(Some(self));
        // Foundation calls this once, when the data is deallocated. A block
        // released without a call drops the body it still holds.
        let release = RcBlock::new(move |_: NonNull<c_void>, _: usize| drop(owner.take()));
        // SAFETY: `start` is valid for `len` bytes until `release` runs, which
        // Foundation does only after the data's last use; nothing writes to
        // the pages after this point, as the body moved into the block. The
        // last release may come on any thread: the block owns only the `Send`
        // body and is called once.
        unsafe {
            NSData::initWithBytesNoCopy_length_deallocator(
                NSData::alloc(),
                start,
                len,
                Some(&release),
            )
        }
    }
}

impl Drop for ResponseBody {
    fn drop(&mut self) {
        if self.len != 0 {
            // SAFETY: exactly the mapping made in `zeroed`, unmapped once; no
            // slice borrowed from `self` can outlive it. A refusal leaves the
            // pages mapped, which is safe, and there is no caller to tell.
            let _ = unsafe { munmap(self.start.cast(), self.len) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ResponseBody;

    fn footprint() -> u64 {
        // SAFETY: an all-zero `rusage_info_v4` is a valid output buffer for
        // this process's own usage record.
        unsafe {
            let mut usage: nix::libc::rusage_info_v4 = std::mem::zeroed();
            assert_eq!(
                nix::libc::proc_pid_rusage(
                    nix::libc::getpid(),
                    nix::libc::RUSAGE_INFO_V4,
                    (&raw mut usage).cast(),
                ),
                0
            );
            usage.ri_phys_footprint
        }
    }

    #[test]
    fn a_body_holds_its_bytes_and_an_empty_one_maps_nothing() {
        let mut body = ResponseBody::zeroed(3 * 16 * 1024 + 5).expect("mapping");
        assert!(body.as_slice().iter().all(|byte| *byte == 0));
        body.as_mut_slice().fill(0x6d);
        assert_eq!(body.len(), 3 * 16 * 1024 + 5);
        assert!(body.as_slice().iter().all(|byte| *byte == 0x6d));
        let mut empty = ResponseBody::zeroed(0).expect("empty");
        assert_eq!((empty.len(), empty.as_mut_slice().len()), (0, 0));
        assert_eq!(empty.into_ns_data().len(), 0);
    }

    // The reason this type exists: a released body is no longer charged to
    // the process, whether it was dropped or handed to Foundation first. The
    // reading is of the whole process, so this relies on nextest giving each
    // test a process of its own.
    #[test]
    fn a_released_body_is_not_charged_to_the_process() {
        const LEN: usize = 12 * 1024 * 1024;
        const SLACK: u64 = LEN as u64 / 4;
        for through_ns_data in [false, true] {
            let before = footprint();
            let mut body = ResponseBody::zeroed(LEN).expect("mapping");
            body.as_mut_slice().fill(0x6d);
            let held = footprint();
            assert!(
                held >= before + LEN as u64 - SLACK,
                "the measurement must see the live body: {before} then {held}"
            );
            if through_ns_data {
                let data = body.into_ns_data();
                assert_eq!(data.len(), LEN);
                // SAFETY: the data is immutable and outlives this borrow. A
                // copy would put a heap block of the same size on the scale.
                assert_eq!(unsafe { data.as_bytes_unchecked() }.last(), Some(&0x6d));
                drop(data);
            } else {
                drop(body);
            }
            let after = footprint();
            assert!(
                after <= before + SLACK,
                "released pages are still charged: {before} then {after}"
            );
        }
    }
}
