//! Independent read-only macOS process-image census for the product fixture.
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

pub(super) fn process_image_path(pid: u32) -> PathBuf {
    use std::os::unix::ffi::OsStringExt as _;
    unsafe extern "C" {
        fn proc_pidpath(
            pid: std::ffi::c_int,
            buffer: *mut std::ffi::c_void,
            size: u32,
        ) -> std::ffi::c_int;
    }
    // Xcode macOS SDK 26.5: PROC_PIDPATHINFO_MAXSIZE=4*MAXPATHLEN=4096.
    const PROC_PIDPATHINFO_MAXSIZE: usize = 4096;
    let queried_pid = std::ffi::c_int::try_from(pid).expect("libproc PID domain");
    assert!(
        queried_pid > 0,
        "process-image census needs a live positive PID"
    );
    let mut bytes = [0_u8; PROC_PIDPATHINFO_MAXSIZE];
    // SAFETY: the private test census passes a positive OS-attributed PID and
    // one live, exclusively borrowed writable array of exactly the declared
    // size. libproc writes at most that bounded size and retains no pointer.
    // No ownership transfer, lifetime extension or target-process mutation occurs.
    let returned = unsafe {
        proc_pidpath(
            queried_pid,
            bytes.as_mut_ptr().cast(),
            u32::try_from(bytes.len()).expect("bounded libproc buffer"),
        )
    };
    let error = (returned <= 0).then(std::io::Error::last_os_error);
    let _ = writeln!(
        std::io::stderr().lock(),
        "KELD_KEL140_PROCESS_IMAGE_CENSUS state={}",
        safe_kernel_image_stage(returned)
    );
    assert!(
        returned > 0,
        "native kernel process-image query failed, error kind={:?}",
        error.as_ref().map(std::io::Error::kind)
    );
    let length = usize::try_from(returned).expect("positive kernel path length");
    assert!(
        length < bytes.len(),
        "kernel image path has no bounded terminator"
    );
    assert_eq!(bytes[length], 0, "kernel path length must exclude its NUL");
    assert!(
        !bytes[..length].contains(&0),
        "kernel path has an interior NUL"
    );
    let image = PathBuf::from(std::ffi::OsString::from_vec(bytes[..length].to_vec()));
    assert!(image.is_absolute(), "kernel image path must be absolute");
    image
}

#[test]
fn kernel_process_image_matches_live_test_executable() {
    assert_eq!(
        fs::canonicalize(process_image_path(std::process::id())).expect("kernel test image"),
        fs::canonicalize(std::env::current_exe().expect("known running test executable"))
            .expect("canonical test image")
    );
}

/// Private image bytes and numeric PIDs are deliberately absent from
/// diagnostic formatting; only the OS-return classification is exposed.
fn safe_kernel_image_stage(returned: i32) -> &'static str {
    if returned > 0 {
        "kernel_image_received"
    } else {
        "kernel_image_unproved"
    }
}

#[cfg(test)]
mod log_privacy_tests {
    use super::safe_kernel_image_stage;

    #[test]
    fn process_image_census_emits_only_fixed_state_labels() {
        assert_eq!(safe_kernel_image_stage(48), "kernel_image_received");
        assert_eq!(safe_kernel_image_stage(-1), "kernel_image_unproved");
        assert_eq!(safe_kernel_image_stage(0), "kernel_image_unproved");
    }
}
