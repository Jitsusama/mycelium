//! A carry a room's session asks of itself, to a room beside its own,
//! on the worker socket, since a room's session has no node socket to
//! ask one through. The ask is read here and nothing carries one yet:
//! each is refused, saying so.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::net::unix::OwnedWriteHalf;

use super::super::{Shared, write};
#[cfg(test)]
use crate::carry::Done;
use crate::carry::ground;
#[cfg(test)]
use crate::declared::Kind;
use crate::facts::Machine;
use crate::store::Store;

/// A carry as the worker socket takes it: the room beside this one its
/// session goes to and why, nothing else. Any other field refuses the
/// ask, so nothing a session adds can name a session, a quest, a
/// fence or a folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Carrying {
    /// The room beside this one its session goes to.
    to: String,
    /// Why it goes, as its session says.
    why: String,
}

/// What a carry taken is answered: the room its session was told to
/// carry to.
#[derive(Debug, Serialize)]
enum Told {
    /// The session was told, and the node carries it on.
    Carrying {
        /// The room it goes to.
        to: String,
    },
}

/// The holds with a carry to a room beside going in this process: by
/// the folder their node keeps its holds in, and their id there.
type Goings = BTreeSet<(PathBuf, String)>;

static GOING: Mutex<Goings> = Mutex::new(BTreeSet::new());

fn going() -> MutexGuard<'static, Goings> {
    // A panic while holding the lock leaves the set as it was before
    // it, so carrying on with it is sound.
    GOING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Answers a connection whose first ask is the carry `asked`, for the
/// process `client`, in one line: the room its session was told to
/// carry to, or why it isn't carried ([`asking`]).
pub(super) async fn carry<S: Store>(
    shared: &Shared<S>,
    client: (i32, Option<u64>),
    asked: Carrying,
    mut writing: OwnedWriteHalf,
) {
    let told = asking(shared, client, asked)
        .await
        .map(|to| Told::Carrying { to });
    // An asker that hung up already hears nothing either way.
    let _ = write(&mut writing, &told).await;
}

/// Tells the one session in the hold the process `client` runs in to
/// carry to the room beside this one that `asked` names.
///
/// # Errors
///
/// Always, yet: no carry is taken through the worker socket.
pub(super) async fn asking<S: Store>(
    shared: &Shared<S>,
    client: (i32, Option<u64>),
    asked: Carrying,
) -> Result<String, String> {
    // The node's other work has its turn first, as it has while a
    // carry that is taken waits on it.
    tokio::task::yield_now().await;
    let (machine, process) = (&shared.machine, client.0);
    let Carrying { to, why } = asked;
    Err(format!(
        "{machine} carries no session through its worker socket yet, so {process} isn't \
         carried to {to} ({why})"
    ))
}

impl<S: Store> Shared<S> {
    /// Whether a carry to `to`, which `there` is, starts nowhere: a
    /// room or a worker takes no carried session.
    pub(in crate::node) fn starts_nowhere(&self, to: &str, there: &Machine) -> bool {
        let _ = (self, to);
        ground::kept_as_lent(there)
    }
}

#[cfg(test)]
mod tests;
