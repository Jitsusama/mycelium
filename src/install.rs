//! Whether the mycelium a process runs is still the one installed. A
//! node is restarted when its machine's configuration changes, but a
//! link's far end, started over SSH or by a provider's program, is not:
//! it would run the build it began with for as long as the link lasts,
//! and a newer build's facts or frames would never reach the other end.
//! So a far end watches what its search path names, and once that is
//! another build than it named as the end began, it ends, for its
//! dialler to start the new one.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often a far end looks at what is installed.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// The `mycelium` that the search path `path` names first, with every
/// link on the way resolved, as a shell starting `mycelium` would run it.
#[must_use]
pub fn installed(path: Option<&OsStr>) -> Option<PathBuf> {
    env::split_paths(path?)
        .map(|folder| folder.join("mycelium"))
        .find(|candidate| candidate.is_file())
        .and_then(|found| fs::canonicalize(found).ok())
}

/// The build installed now, if it isn't `held`, the one this process
/// holds its search path against ([`began`]).
#[must_use]
pub fn newer(held: &Path, installed: Option<PathBuf>) -> Option<PathBuf> {
    installed.filter(|found| found != held)
}

/// The build this process began as, with every link resolved, read once
/// at its start: a link resolved later may name a newer build already.
#[must_use]
pub fn running() -> Option<PathBuf> {
    env::current_exe().and_then(fs::canonicalize).ok()
}

/// What a far end holds its search path against: the build that path
/// `named` as this end began, and only where it named none, the build
/// it `running` began as. The two differ on a machine whose search
/// path names one build that starts another, as a room's does once it
/// takes a build: held against the one it runs, such an end would read
/// the path's as newer at its first look and end, and so would each
/// end dialled after it, a minute in. A path moved between this
/// process's start and its first read of it is held as it reads then,
/// so that one move is missed; the node such an end serves is started
/// again by what moved it, and the link ends with that.
#[must_use]
pub fn began(running: Option<PathBuf>, named: Option<PathBuf>) -> Option<PathBuf> {
    named.or(running)
}

/// The build this process holds its search path against
/// ([`began`]), read once at its start.
#[must_use]
pub fn held() -> Option<PathBuf> {
    began(running(), installed(env::var_os("PATH").as_deref()))
}

/// Waits until the search path names another build than `held`, and
/// says which. Never, where this process could say neither what its
/// path named nor what it runs.
pub async fn replaced(held: Option<PathBuf>) -> PathBuf {
    let Some(held) = held else {
        return std::future::pending().await;
    };
    let mut looking =
        tokio::time::interval_at(tokio::time::Instant::now() + LOOK_EVERY, LOOK_EVERY);
    loop {
        looking.tick().await;
        if let Some(newer) = newer(&held, installed(env::var_os("PATH").as_deref())) {
            return newer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    /// A build named `name` in `store`, as an executable file.
    fn build(store: &Path, name: &str) -> PathBuf {
        let bin = store.join(name).join("bin");
        fs::create_dir_all(&bin).expect("a build's folder");
        let program = bin.join("mycelium");
        fs::write(&program, "#!/bin/sh\n").expect("a build");
        program
    }

    #[test]
    fn the_first_mycelium_the_search_path_names_is_the_one_installed() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let empty = dir.path().join("empty");
        fs::create_dir_all(&empty).expect("a folder");
        let first = build(dir.path(), "first");
        let second = build(dir.path(), "second");
        let path: OsString = env::join_paths([
            empty,
            first.parent().expect("its bin").to_owned(),
            second.parent().expect("its bin").to_owned(),
        ])
        .expect("a search path");
        assert_eq!(
            installed(Some(&path)),
            fs::canonicalize(&first).ok(),
            "a folder without one is passed over, and the first found is taken"
        );
        assert_eq!(installed(None), None, "no search path names nothing");
    }

    #[test]
    fn a_profile_moved_to_another_build_names_it() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let old = build(dir.path(), "old");
        let new = build(dir.path(), "new");
        let profile = dir.path().join("profile");
        std::os::unix::fs::symlink(old.parent().expect("its bin"), &profile).expect("linked");
        let path = profile.clone().into_os_string();
        let running = installed(Some(&path)).expect("the old build");

        assert_eq!(
            newer(&running, installed(Some(&path))),
            None,
            "while the profile names it, the build running is the one installed"
        );
        fs::remove_file(&profile).expect("unlinked");
        std::os::unix::fs::symlink(new.parent().expect("its bin"), &profile).expect("relinked");
        assert_eq!(
            newer(&running, installed(Some(&path))),
            fs::canonicalize(&new).ok(),
            "once it names another, that one is newer"
        );
    }

    // A room's take lays a build its search path doesn't name: the path
    // names the image's, which starts the one taken. On 6 December every
    // link dialled into such a room ended itself a minute in, for good,
    // as its far end read the image's as a newer build installed.
    #[test]
    fn a_far_end_ends_only_once_its_search_path_names_another_than_it_did() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let image = build(dir.path(), "image");
        let taken = build(dir.path(), "taken");
        let next = build(dir.path(), "next");
        let profile = dir.path().join("profile");
        std::os::unix::fs::symlink(image.parent().expect("its bin"), &profile).expect("linked");
        let path = profile.clone().into_os_string();
        let running = fs::canonicalize(&taken).ok();

        let held = began(running.clone(), installed(Some(&path))).expect("a build to hold to");
        assert_eq!(
            newer(&held, installed(Some(&path))),
            None,
            "the path names what it named as this end began, so nothing newer is installed"
        );
        fs::remove_file(&profile).expect("unlinked");
        std::os::unix::fs::symlink(next.parent().expect("its bin"), &profile).expect("relinked");
        assert_eq!(
            newer(&held, installed(Some(&path))),
            fs::canonicalize(&next).ok(),
            "once it names another than it did, that one is newer"
        );
        assert_eq!(
            began(running.clone(), None),
            running,
            "a path that named none is held against the build this end runs"
        );
        assert_eq!(
            began(running.clone(), running.clone()),
            running,
            "and one that named the build it runs, against that"
        );
    }
}
