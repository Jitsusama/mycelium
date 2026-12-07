//! What this machine's node itself said under its own name.
//!
//! Only the node says a line under its name, yet a file's name and
//! words say nothing of who put it in `messages/`, and any session
//! of the node's account may lay one there, one held in a fence
//! among them. So before such a line is put, the node, and a link
//! and a share that say one, keep the digest of all it says in a
//! folder of the account's alone beside the claims, `spoken-own/`,
//! which a fence shows its sessions read-only at most. A line kept
//! under the node's name whose record doesn't hold what the line
//! says is none the node said. A record goes when its message
//! does, a week after it was sent.
//!
//! A node from before keeps no record, and an end of this build may
//! answer beside one, as where a machine's build is ahead of its
//! node's. So a node that keeps records says so, by a mark among
//! the claims, as it starts, and until the mark stands every line
//! under the node's name is read as its own, as it was before.

use std::io;

use serde_json::Value;

use super::{Folders, now, safe, sent_at, write_whole};
use crate::store::folder::{Folder, Kind};
use crate::store::tidy::KEPT;

/// The file, among the claims, that says this machine's node keeps a
/// record of each line said under its name. It holds when the first
/// such node started, and is never taken away.
const KEEPS: &str = "node.keeps-spoken";

/// The folder, among the claims, the records are kept in: one file a
/// line, named by its id and holding its digest.
const OWN: &str = "spoken-own";

impl Folders {
    /// The folder of records, made where it is missing, this
    /// account's alone.
    fn spoken_own(&self) -> io::Result<Folder> {
        Folder::own_at(&self.claims.join(OWN))
    }

    /// Says a node that keeps records runs here, and lets go of each
    /// record a week old, as [`Store::keeps_spoken`] says.
    ///
    /// [`Store::keeps_spoken`]: crate::store::Store::keeps_spoken
    pub(super) fn spoken_marked(&self) -> io::Result<()> {
        self.spoken_expired(now());
        if Folder::open(&self.claims, &[])?.holds(KEEPS) {
            return Ok(());
        }
        write_whole(&self.claims, KEEPS, &Value::from(now()))
    }

    /// Keeps `said` as what the line `id` says.
    pub(super) fn spoken_kept(&self, id: &str, said: &str) -> io::Result<()> {
        let name = safe(id)?;
        self.spoken_own()?.write_whole(name, said.as_bytes())
    }

    /// Whether the record of the line `id` holds `said`, or no node
    /// here has said it keeps records. A mark or a record that can't
    /// be read holds nothing.
    pub(super) fn spoken_holds(&self, id: &str, said: &str) -> bool {
        let Ok(claims) = Folder::open(&self.claims, &[]) else {
            return false;
        };
        if !claims.holds(KEEPS) {
            return true;
        }
        let kept = || self.spoken_own().ok()?.read(safe(id).ok()?).ok()?;
        kept().is_some_and(|kept| kept == said.as_bytes())
    }

    /// Lets go of each record whose line was sent [`KEPT`] before
    /// `now`, or is named as no line is, a write still staged aside.
    /// One that can't be let go stays for the next.
    pub(super) fn spoken_expired(&self, now: i64) {
        let Ok(own) = self.spoken_own() else {
            return;
        };
        for (name, kind) in own.names().unwrap_or_default() {
            // A write stages under a dot, and is no record yet.
            let kept = name.starts_with('.') || sent_at(&name).is_some_and(|at| at >= now - KEPT);
            if kind == Kind::File && !kept {
                let _ = own.remove(&name);
            }
        }
    }
}
