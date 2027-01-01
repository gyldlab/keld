//! The retained directory of one `keld dev` stage (macOS and Linux).
//!
//! The CLI, the Host and the macOS Guardian delete a stage only through this
//! handle, so a replaced path or ancestor cannot redirect the deletion.

use std::io;
use std::path::Path;

use cap_std::fs::{Dir, MetadataExt as _, PermissionsExt as _};

/// An open handle to one private stage directory.
#[derive(Debug)]
pub struct DevStageDir(Dir);

impl DevStageDir {
    /// Opens an existing stage without following a link at its name.
    ///
    /// # Errors
    /// Fails when the directory cannot be opened or its mode is not `0700`.
    pub fn open(path: &Path) -> io::Result<Self> {
        use rustix::fs::{Mode, OFlags, open};

        let directory = Dir::from_std_file(std::fs::File::from(open(
            path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?));
        if directory.dir_metadata()?.permissions().mode() & 0o7777 != 0o700 {
            return Err(io::Error::other("the stage directory mode is not 0700"));
        }
        Ok(Self(directory))
    }

    /// Opens a stage that the caller created just now. It must still be empty:
    /// a directory swapped in before this open then holds nothing to delete.
    ///
    /// # Errors
    /// Fails like [`Self::open`], or when the directory has an entry.
    pub fn open_new(path: &Path) -> io::Result<Self> {
        let stage = Self::open(path)?;
        if stage.0.entries()?.next().is_some() {
            return Err(io::Error::other("the new stage directory is not empty"));
        }
        Ok(stage)
    }

    /// `<device>:<inode>` of the open directory.
    ///
    /// # Errors
    /// Fails when the directory metadata cannot be read.
    pub fn identity(&self) -> io::Result<String> {
        let metadata = self.0.dir_metadata()?;
        Ok(format!("{}:{}", metadata.dev(), metadata.ino()))
    }

    /// Deletes the opened directory. A stage that is already gone is a success.
    ///
    /// # Errors
    /// Fails when an entry or the directory cannot be deleted.
    pub fn remove(self) -> io::Result<()> {
        match self.0.remove_open_dir_all() {
            Err(source) if source.kind() != io::ErrorKind::NotFound => Err(source),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DevStageDir;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    #[test]
    fn a_new_stage_must_be_an_empty_private_directory_and_not_a_link() {
        let temp = tempfile::tempdir().expect("stage fixture");
        let stage = temp.path().join("stage");
        fs::create_dir(&stage).expect("stage directory");
        fs::set_permissions(&stage, fs::Permissions::from_mode(0o700)).expect("private mode");
        DevStageDir::open_new(&stage).expect("empty private stage");

        let link = temp.path().join("link");
        symlink(&stage, &link).expect("link to the stage");
        DevStageDir::open_new(&link).expect_err("a link is refused");

        fs::write(stage.join("keep"), b"other data").expect("entry");
        DevStageDir::open_new(&stage).expect_err("a directory with data is refused");
        assert!(stage.join("keep").exists(), "refusal deletes nothing");

        fs::set_permissions(&stage, fs::Permissions::from_mode(0o755)).expect("public mode");
        DevStageDir::open(&stage).expect_err("a public directory is refused");
    }
}
