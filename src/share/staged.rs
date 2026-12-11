//! A file's bytes staged beside where they go, flushed, and renamed
//! into place.
//!
//! The share lays every file so. Nobody reads half of one, and a
//! machine reset just after holds no file of that name with nothing
//! in it: a name can outlast a reset that its bytes, never flushed,
//! do not. The folder is not flushed, so after a reset the name may
//! read as it stood before.
//!
//! The two halves are apart so that a record's bytes are written and
//! flushed before its quest's lock is waited for, and only renamed
//! under it: a session waits out a rename, never a disk.
//!
//! The flush is the system's own of a file. On a Mac that is not the
//! drive's full flush, which the tree asks elsewhere of a file
//! written now and then: by its manual a power cut there may still
//! lose what a reset does not. The full flush costs more, by reading
//! and by no measure here, and every file a share lays would pay it.

use std::fs;
use std::io;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::ledger::{Seen, seen};

/// The bits of a mode that say who may read, write and run a file.
pub(super) const PERMISSIONS: u32 = 0o777;

/// A file's bytes under a hidden name beside where they go, flushed
/// and not yet renamed there. One dropped unplaced takes its hidden
/// file away, whatever kept it from its place.
pub(super) struct Staged {
    hidden: PathBuf,
    path: PathBuf,
    placed: bool,
}

impl Staged {
    /// Writes `bytes` under a hidden name beside `path` and flushes
    /// them to their disk.
    ///
    /// The file is made at `mode`, or at the mode `path` has already, and
    /// only then written, so a secret is never readable by more than it
    /// should be.
    pub(super) fn write(path: &Path, bytes: &[u8], mode: Option<u32>) -> io::Result<Self> {
        let folder = path
            .parent()
            .ok_or_else(|| io::Error::other(format!("{} is in no folder", path.display())))?;
        fs::create_dir_all(folder)?;
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other(format!("{} names no file", path.display())))?;
        let hidden = folder.join(format!(
            ".{}.{}.mycelium.tmp",
            name.to_string_lossy(),
            std::process::id()
        ));
        let mode = match mode {
            Some(mode) => Some(mode & PERMISSIONS),
            None => fs::metadata(path)
                .ok()
                .map(|held| held.permissions().mode() & PERMISSIONS),
        };
        // One left by an earlier process of the same id would keep its mode.
        let _ = fs::remove_file(&hidden);
        let staged = Self {
            hidden,
            path: path.to_owned(),
            placed: false,
        };
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        if let Some(mode) = mode {
            options.mode(mode);
        }
        let mut file = options.open(&staged.hidden)?;
        if let Some(mode) = mode {
            // The mask may have taken bits the mode gives; it never adds any.
            file.set_permissions(fs::Permissions::from_mode(mode))?;
        }
        file.write_all(bytes)?;
        rustix::fs::fsync(&file)?;
        Ok(staged)
    }

    /// Renames the hidden file over the path it was staged for.
    ///
    /// Answers what the file holds as the ledger sees it, taken from the
    /// staged file, whose size and time its rename keeps: seen after the
    /// rename, a session's write landing in between would be taken for
    /// this one, and never cross.
    pub(super) fn place(mut self) -> io::Result<Option<Seen>> {
        let written = seen(&self.hidden);
        fs::rename(&self.hidden, &self.path)?;
        self.placed = true;
        written
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.placed {
            // Nothing reads a staged file, so one left behind is only clutter.
            let _ = fs::remove_file(&self.hidden);
        }
    }
}
