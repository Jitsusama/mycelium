//! What the node answers a worker's ask with, apart from the socket
//! that asks it, so each stays a file a reader holds whole.

use serde::Serialize;
use serde_json::Value;

use super::{Told, hyphae, sprout};
use crate::wire::Started;

/// What the node answers a worker's ask with, when it is done.
#[derive(Debug, Serialize)]
pub(super) enum Said {
    /// Its presence is held.
    Present,
    /// Its presence is held, and lists groups that don't count: the
    /// first [`super::holding::MOST_TOLD`] of them, each with where it
    /// was listed and why, and how many `more` there are. One that
    /// lists none such is answered as before, so a client that reads
    /// `Present` alone reads what it did.
    #[serde(rename = "Present")]
    PresentBut {
        uncounted: Vec<Told>,
        #[serde(skip_serializing_if = "Option::is_none")]
        more: Option<usize>,
    },
    /// Its message is kept, as the node wrote it.
    Sent(Value),
    /// Its leases are kept, as the node wrote its holding.
    Leased,
    /// The kinds of file this node's store tidies, so its harness
    /// needn't; none where it tidies nothing.
    Tidies { kinds: &'static [&'static str] },
    /// Its watch has begun.
    Watching,
    /// The hold it runs in is ending, as it asked: its program is told
    /// to end next.
    Ending,
    /// The hold it runs in, `held`, starts next with what it named.
    Named { held: String },
    /// The hold it runs in, `held`, starts next as it would have had
    /// it named nothing.
    Unnamed { held: String },
    /// The hold it runs in is marked parked, as its program would.
    Parked,
    /// The lane it sprouted started, held on `machine` as `held`.
    Sprouted { machine: String, held: String },
    /// The lane its cell sprouted beside ended, as its room answered.
    Ended(sprout::Ended),
    /// The builder it borrows is being lent, as the machine it borrows
    /// from started the lend.
    Started(Started),
    /// The cells of this machine: the node's realm, and its records of
    /// the sessions here and of this machine, as the daemon interface
    /// lists them; and whether the hold that asked reads the realm
    /// whole ([`super::reads`]), or why it reads this machine `alone`.
    Cells {
        realm: String,
        sessions: Vec<Value>,
        machines: Vec<Value>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        whole: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        alone: Option<String>,
    },
    /// A page of the index of quests: each record as the daemon
    /// interface lists it, the first by id, and how many `more` follow
    /// the last of them.
    Hyphae(hyphae::Page),
    /// One quest's record, and the document asked for of it, if one
    /// was: sent whole, or kept and why.
    Hypha(hyphae::One),
    /// The cover, each unit as it is written, and nothing of which
    /// cell wants one.
    Wanted { units: Vec<String> },
}
