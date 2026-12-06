//! A folder other accounts may write in, closed by one of this account's
//! alone. There a file's name, owner and words say nothing of who put it
//! there: an account that may write in the folder can lay a file, or
//! give one of this account's another name. So each file this account
//! writes there is made in its own folder, under a name that says its
//! inode, and linked into the shared one from there; and a file there is
//! read, touched and written over as this account's only where its own
//! folder holds the link to that very file under its name. The shared
//! name is only looked at: what is read is read through the link.

use std::fs;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, FileType, Mode, OFlags};

use super::{Folder, staged_as};

/// How often a file in a shared folder is looked at again where a write
/// lands between the look at it and the look at its link.
const LOOKS_MOST: usize = 8;

/// The name, in the folder that closes a shared one, of the link to the
/// file of `inode` written there as `name`: each file written has a link
/// of its own, so the one written over stands until the new one does.
fn link_name(name: &str, inode: u64) -> String {
    format!("{name}@{inode}")
}

/// That the file `name` in a shared folder is none this account wrote
/// there: refused as one it may not open is.
fn laid(name: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{name:?} isn't a file this node's account wrote there"),
    )
}

/// Whether two stats are of one plain file.
fn one_file(one: &rustix::fs::Stat, other: &rustix::fs::Stat) -> bool {
    one.st_ino == other.st_ino
        && one.st_dev == other.st_dev
        && FileType::from_raw_mode(other.st_mode) == FileType::RegularFile
}

impl Folder {
    /// The folder at `path`, made if it is missing, for this account
    /// alone: one another account may write in is refused, since what it
    /// holds is taken as this account's own word.
    pub fn own_at(path: &Path) -> io::Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        let folder = Self::open(path, &[])?;
        if !folder.own() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} isn't this account's alone", path.display()),
            ));
        }
        Ok(folder)
    }

    /// This folder, closed by `own`, a folder of this account's alone
    /// ([`Self::own_at`]): a file here is read, touched and written
    /// over as this account's only where `own` holds the link to that
    /// very file under its name, and anything else of the name is
    /// refused as a file this account may not open is.
    pub fn closed_by(self, own: &Self) -> io::Result<Self> {
        Ok(Self(self.0, Some(own.0.try_clone()?)))
    }

    /// Whether a file made in `own` can be linked into this folder, as
    /// closing it takes: not across two file systems, nor on one that
    /// keeps no second name.
    pub fn links_from(&self, own: &Self) -> io::Result<()> {
        let staged = staged_as("link");
        let made = rustix::fs::openat(
            &own.0,
            staged.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )
        .and_then(|_| {
            let flags = AtFlags::empty();
            rustix::fs::linkat(&own.0, staged.as_str(), &self.0, staged.as_str(), flags)
        });
        let _ = rustix::fs::unlinkat(&self.0, staged.as_str(), AtFlags::empty());
        let _ = rustix::fs::unlinkat(&own.0, staged.as_str(), AtFlags::empty());
        made.map_err(io::Error::from)
    }

    /// Takes out of the folder that closes this one each link whose file
    /// no longer stands here under its name, and each write left staged
    /// there: a write that was cut short, or a file another account took
    /// away, leaves one, and no write is under way while this holds the
    /// folder's lock. A folder nothing closes is left as it is.
    pub fn sweep(&self) -> io::Result<()> {
        let Some(own) = &self.1 else {
            return Ok(());
        };
        let _held = locked(own)?;
        for (kept, _) in Self(own.try_clone()?, None).names()? {
            let stands = kept.rsplit_once('@').is_some_and(|(name, inode)| {
                matches!(self.looked(name), Ok(Some(found)) if inode.parse() == Ok(found.st_ino))
            });
            if !stands {
                let _ = rustix::fs::unlinkat(own, kept.as_str(), AtFlags::empty());
            }
        }
        Ok(())
    }

    /// The stat of the plain file `name` in this folder, looked at
    /// without opening or following it; none where it isn't there.
    /// Anything else of that name is refused.
    fn looked(&self, name: &str) -> io::Result<Option<rustix::fs::Stat>> {
        match rustix::fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(found) if FileType::from_raw_mode(found.st_mode) == FileType::RegularFile => {
                Ok(Some(found))
            }
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{name:?} isn't a plain file"),
            )),
            Err(rustix::io::Errno::NOENT) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// The file standing as `name` in this folder, opened with `flags`
    /// through its link in `own`, which closes this folder; none where
    /// no file has the name. A file whose link `own` doesn't hold is
    /// refused ([`laid`]). A write puts the new file's link in `own`
    /// before the file takes the name and takes the old one's after, so
    /// a link missing for a file that still has the name was never
    /// there; one whose file changed meanwhile is looked at again.
    pub(super) fn linked(
        &self,
        own: &OwnedFd,
        name: &str,
        flags: OFlags,
    ) -> io::Result<Option<fs::File>> {
        for _ in 0..LOOKS_MOST {
            let Some(found) = self.looked(name)? else {
                return Ok(None);
            };
            let link = link_name(name, found.st_ino);
            let flags = flags | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
            match rustix::fs::openat(own, link.as_str(), flags, Mode::empty()) {
                Ok(file) if one_file(&found, &rustix::fs::fstat(&file)?) => {
                    return Ok(Some(fs::File::from(file)));
                }
                Ok(_) | Err(rustix::io::Errno::NOENT) => {}
                Err(error) => return Err(error.into()),
            }
            if (self.looked(name)?).is_some_and(|again| one_file(&found, &again)) {
                return Err(laid(name));
            }
        }
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            format!("{name:?} was written over each time it was looked at"),
        ))
    }

    /// Writes `bytes` as `name` in this folder, whole, from `own`, which
    /// closes it: made in `own` with its mode given, so no rule of the
    /// shared folder's lets another account write in it or link it;
    /// named there by its inode; then linked into this folder and
    /// renamed into place. Every other link kept for the name goes
    /// last, so a file of this account's that another took out of the
    /// way can't be put back as its word once it has said another. One
    /// writer at a time, of every process of this account, holds
    /// `own`'s lock, so none takes another's link.
    pub(super) fn write_linked(&self, own: &OwnedFd, name: &str, bytes: &[u8]) -> io::Result<()> {
        let _held = locked(own)?;
        let staged = staged_as(name);
        let mut link = None;
        let written = rustix::fs::openat(
            own,
            staged.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o644),
        )
        .map_err(io::Error::from)
        .and_then(|file| {
            let kept = link_name(name, rustix::fs::fstat(&file)?.st_ino);
            fs::File::from(file).write_all(bytes)?;
            rustix::fs::renameat(own, staged.as_str(), own, kept.as_str())?;
            let kept = link.insert(kept).as_str();
            rustix::fs::linkat(own, kept, &self.0, staged.as_str(), AtFlags::empty())?;
            rustix::fs::renameat(&self.0, staged.as_str(), &self.0, name)?;
            Ok(())
        });
        if written.is_ok() {
            unlink_others(own, name, link.as_deref());
        } else {
            let _ = rustix::fs::unlinkat(&self.0, staged.as_str(), AtFlags::empty());
            for left in [Some(staged), link].into_iter().flatten() {
                let _ = rustix::fs::unlinkat(own, left.as_str(), AtFlags::empty());
            }
        }
        written
    }
}

/// Takes out of `own`, a folder of this account's alone, every link kept
/// there for the file `name` of the folder it closes, but `kept`.
pub(super) fn unlink_others(own: &OwnedFd, name: &str, kept: Option<&str>) {
    let listed = own.try_clone().and_then(|own| Folder(own, None).names());
    for (link, _) in listed.unwrap_or_default() {
        let of_name = link.rsplit_once('@').is_some_and(|(of, _)| of == name);
        if of_name && Some(link.as_str()) != kept {
            let _ = rustix::fs::unlinkat(own, link.as_str(), AtFlags::empty());
        }
    }
}

/// Holds the lock of `own`, a folder of this account's alone, until what
/// it answers is dropped: taken on an opening of its own, so it holds
/// against every other writer, of this process and of any other.
pub(super) fn locked(own: &OwnedFd) -> io::Result<OwnedFd> {
    let held = rustix::fs::openat(
        own,
        ".",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    rustix::fs::flock(&held, rustix::fs::FlockOperation::LockExclusive)?;
    Ok(held)
}
