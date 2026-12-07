//! Whether a quest this machine holds is marked to keep its documents
//! home, as a link asks of each session it tells a worker of: read
//! from the quest's README as every answer reads the mark, and no
//! more than once in a while a quest, since a link asks it of every
//! session each time it tells of them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::io::Errno;

use super::{file_in, folder_in, marked_home, root_at};
use crate::forage;

/// How long one reading of a quest's mark stands: a quest marked, or
/// its mark taken off, is told of so this much later at the latest.
const STANDS: Duration = Duration::from_secs(60);

/// The most quests whose reading is kept, past which each is read
/// afresh: a session names its own quest, so any number may be asked
/// of.
const MOST: usize = 4096;

/// The quests of one store, when each one's mark was last read and
/// what it read as.
#[derive(Default)]
struct Read {
    store: PathBuf,
    quests: HashMap<String, (Instant, bool)>,
}

thread_local! {
    /// What was last read on this thread, of the store last asked of:
    /// a node keeps one store, and nothing waits on another thread to
    /// ask.
    static READ: RefCell<Read> = RefCell::default();
}

/// Whether `store` holds something by the id `quest` and keeps its
/// documents home, as its README read within [`STANDS`] says
/// ([`marked_home`]). An id that is no quest's and a quest `store`
/// holds nothing of are marked by nothing here: one a worker began
/// that this machine never took up is the worker's to name. What is
/// there and can't be read as a quest is taken as marked, as every
/// reading of the mark takes it: a folder with no README, a link, a
/// store that won't open.
pub(crate) fn marked_here(store: &Path, quest: &str) -> bool {
    if !forage::is_quest_id(quest) {
        return false;
    }
    READ.with_borrow_mut(|read| {
        if read.store != store {
            *read = Read {
                store: store.to_owned(),
                quests: HashMap::new(),
            };
        }
        if let Some((at, marked)) = read.quests.get(quest)
            && at.elapsed() < STANDS
        {
            return *marked;
        }
        let marked = marked_now(store, quest);
        if read.quests.len() >= MOST {
            read.quests.clear();
        }
        read.quests
            .insert(quest.to_owned(), (Instant::now(), marked));
        marked
    })
}

/// Whether `store` holds `quest` marked, read now ([`marked_here`]).
fn marked_now(store: &Path, quest: &str) -> bool {
    let readme = || -> Result<Option<fs::File>, Errno> {
        let Some(root) = root_at(store)? else {
            return Ok(None);
        };
        let Some(folder) = folder_in(&root, quest)? else {
            return Ok(None);
        };
        file_in(&folder, "README.md")
    };
    match readme() {
        Ok(Some(readme)) => marked_home(readme).unwrap_or(true),
        // No quest read: none is there, or what is there is no quest.
        Ok(None) => !matches!(
            store.join(quest).symlink_metadata(),
            Err(error) if error.kind() == ErrorKind::NotFound
        ),
        Err(_) => true,
    }
}
