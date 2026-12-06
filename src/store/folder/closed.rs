//! A folder other accounts may write in, closed by one of this account's
//! alone. There a file's name, owner and words say nothing of who put it
//! there: an account that may write in the folder can lay a file, or
//! give one of this account's another name. So each file this account
//! writes there is made in its own folder, under a name that says its
//! inode, and linked into the shared one from there; and a file there is
//! read, touched and written over as this account's only where its own
//! folder holds the link to that very file under its name. The shared
//! name is only looked at: what is read is read through the link.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, FileType, FlockOperation, Mode, OFlags};
use rustix::io::Errno;

use super::{Folder, moment, staged_as, whole};

/// How often a file in a shared folder is looked at again where a write
/// lands between the look at it and the look at its link.
const LOOKS_MOST: usize = 8;

/// The name, in the folder that closes a shared one, of the link to the
/// file of `inode` written there as `name`: each file written has a link
/// of its own, so the one written over stands until the new one does.
fn link_name(name: &str, inode: u64) -> String {
    format!("{name}@{inode}")
}

/// The name a trial link is made under ([`Folder::links_from`]), `chosen`
/// so no other account can tell it beforehand; it holds no `@`, so one
/// left in the folder that closes another is swept as a staged write is.
fn trial_name(chosen: u64) -> String {
    format!(".link-{chosen:016x}.mycelium.tmp")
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
    /// alone: another account's is refused, since what it holds is
    /// taken as this account's own word, and one of this account's
    /// made before with more than its own bits is given its own alone,
    /// so no other account lists its links or holds its lock.
    pub fn own_at(path: &Path) -> io::Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        let folder = Self::open(path, &[])?;
        let found = rustix::fs::fstat(&folder.0)?;
        if found.st_uid != rustix::process::geteuid().as_raw() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} isn't this account's own", path.display()),
            ));
        }
        if Mode::from_raw_mode(found.st_mode).intersects(Mode::RWXG | Mode::RWXO) {
            rustix::fs::fchmod(&folder.0, Mode::RWXU)?;
        }
        Ok(folder)
    }

    /// Whether a folder of this account's alone closes this one.
    pub const fn closed(&self) -> bool {
        self.1.is_some()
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
    /// closing it takes: it can't across two file systems, nor on one
    /// that keeps no second name, and only those answer that it can't.
    /// Any other failure is refused as itself, never read as leave to
    /// go unclosed: an account that may write here could bring one
    /// about. So the trial is made under a name no other account can
    /// tell beforehand, again under another where that name stands,
    /// and under `own`'s lock, so no sweep of another store's takes it.
    pub fn links_from(&self, own: &Self) -> io::Result<bool> {
        use std::hash::BuildHasher;
        let _held = locked(&own.0)?;
        let mut tried = Err(Errno::EXIST);
        for _ in 0..LOOKS_MOST {
            let chosen = std::hash::RandomState::new().hash_one(0);
            #[cfg(test)]
            let chosen = (super::super::folders::TRIAL.take()).unwrap_or(chosen);
            let staged = trial_name(chosen);
            let flags =
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            tried = rustix::fs::openat(&own.0, staged.as_str(), flags, Mode::RUSR | Mode::WUSR)
                .and_then(|_| {
                    let flags = AtFlags::empty();
                    rustix::fs::linkat(&own.0, staged.as_str(), &self.0, staged.as_str(), flags)
                });
            if tried.is_ok() {
                let _ = rustix::fs::unlinkat(&self.0, staged.as_str(), AtFlags::empty());
            }
            let _ = rustix::fs::unlinkat(&own.0, staged.as_str(), AtFlags::empty());
            if tried != Err(Errno::EXIST) {
                break;
            }
        }
        match tried {
            Ok(()) => Ok(true),
            Err(Errno::XDEV | Errno::PERM | Errno::NOTSUP | Errno::MLINK) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// Takes out of the folder that closes this one every link kept for
    /// `name` but that of the file standing under it now: what is owed
    /// a name let go whose file didn't read, as one another account
    /// took out of the way doesn't, so nothing put back under the name
    /// is this account's word. A folder nothing closes keeps none.
    pub fn forget(&self, name: &str) -> io::Result<()> {
        let Some(own) = &self.1 else {
            return Ok(());
        };
        let _held = locked(own)?;
        let stands = (self.looked(name).ok().flatten()).map(|found| link_name(name, found.st_ino));
        unlink_others(own, name, stands.as_deref());
        Ok(())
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
            Err(Errno::NOENT) => Ok(None),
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
                Ok(_) | Err(Errno::NOENT) => {}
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

    /// What this account last wrote under each name in this folder, by
    /// name: read through the links the folder that closes this one
    /// keeps, never through the names here. So a file another account
    /// wrote over, renamed or took away reads as it was written, until
    /// this account writes its name again or lets it go. With `only`,
    /// that name's alone. It holds the lock every writer takes, so no
    /// write is under way while it reads; where a write cut short left
    /// two links of a name, the one written later is read. A link that
    /// can't be read is left out; nothing where no folder closes this
    /// one. A folder read so is never swept ([`Self::sweep`]), which
    /// takes out each link whose file no longer has its name.
    pub fn kept(&self, only: Option<&str>) -> io::Result<BTreeMap<String, Vec<u8>>> {
        let Some(own) = &self.1 else {
            return Ok(BTreeMap::new());
        };
        let _held = locked(own)?;
        let mut newest: BTreeMap<String, ((i128, u64), String)> = BTreeMap::new();
        for (link, _) in Self(own.try_clone()?, None).names()? {
            let Some((name, inode)) = link.rsplit_once('@') else {
                continue;
            };
            let Ok(inode) = inode.parse::<u64>() else {
                continue;
            };
            if only.is_some_and(|only| only != name) {
                continue;
            }
            let Ok(found) = rustix::fs::statat(own, link.as_str(), AtFlags::SYMLINK_NOFOLLOW)
            else {
                continue;
            };
            let written = (moment(found.st_mtime, found.st_mtime_nsec), inode);
            if newest.get(name).is_none_or(|(at, _)| *at < written) {
                newest.insert(name.to_owned(), (written, link));
            }
        }
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let read = |(name, (_, link)): (String, (_, String))| {
            let file = rustix::fs::openat(own, link.as_str(), flags, Mode::empty()).ok()?;
            let found = rustix::fs::fstat(&file).ok()?;
            if FileType::from_raw_mode(found.st_mode) != FileType::RegularFile {
                return None;
            }
            let bytes = whole(fs::File::from(file), &name).ok()?;
            Some((name, bytes))
        };
        Ok(newest.into_iter().filter_map(read).collect())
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
/// there for the file `name` of the folder it closes, but `kept`. One
/// that can't be taken is said, since it stands until this account's
/// next store opens, and the file it names could be put back meanwhile.
pub(super) fn unlink_others(own: &OwnedFd, name: &str, kept: Option<&str>) {
    let listed = own.try_clone().and_then(|own| Folder(own, None).names());
    let links = match listed {
        Ok(links) => links,
        Err(error) => {
            said!("the links kept for {name:?} couldn't be listed, so none was taken: {error}");
            return;
        }
    };
    for (link, _) in links {
        let of_name = link.rsplit_once('@').is_some_and(|(of, _)| of == name);
        if of_name
            && Some(link.as_str()) != kept
            && let Err(error) = rustix::fs::unlinkat(own, link.as_str(), AtFlags::empty())
            && error != Errno::NOENT
        {
            said!("the link {link:?} kept for a file written over couldn't be taken: {error}");
        }
    }
}

/// The lock of a folder of this account's alone, held until dropped.
pub(super) struct Locked(OwnedFd);

impl Drop for Locked {
    /// Let go by its own call, not only as its opening closes: a
    /// process this one starts meanwhile holds that opening too, from
    /// its fork until its exec, and every writer would wait on it.
    fn drop(&mut self) {
        let _ = rustix::fs::flock(&self.0, FlockOperation::Unlock);
    }
}

/// Holds the lock of `own`, a folder of this account's alone, until what
/// it answers is dropped: taken on an opening of its own, so it holds
/// against every other writer, of this process and of any other.
pub(super) fn locked(own: &OwnedFd) -> io::Result<Locked> {
    let held = rustix::fs::openat(
        own,
        ".",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    rustix::fs::flock(&held, FlockOperation::LockExclusive)?;
    Ok(Locked(held))
}
