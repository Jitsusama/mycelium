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
//! says is none the node said. A record goes once its line is a
//! week old and kept no longer.
//!
//! A node from before keeps no record, and an end of this build may
//! answer beside one, as where a machine's build is ahead of its
//! node's. So a node that keeps records says so, by a mark among
//! the claims, in its first read of the lines kept, and until the
//! mark stands every line under the node's name is read as its own,
//! as it was before. The node that first lays the mark keeps a
//! record of each such line held then, so none said before it is
//! disowned.

use std::io;

use serde_json::Value;

use super::{Folders, now, safe, sent_at, write_whole};
use crate::store::Store;
use crate::store::folder::{Folder, Kind};
use crate::store::tidy::KEPT;

/// The file, among the claims, that says this machine's node keeps a
/// record of each line said under its name. It holds when the first
/// such node started, for whoever reads the folder: nothing here
/// reads it, and it is never taken away.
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

    /// Whether a node here has said it keeps records. Anything in
    /// the mark's place but a plain file, or claims that can't be
    /// read, is an error: it can't be told.
    fn spoken_stands(&self) -> io::Result<bool> {
        Ok(Folder::open(&self.claims, &[])?.read(KEEPS)?.is_some())
    }

    /// Says a node that keeps records runs here, as
    /// [`Store::keeps_spoken`] says, and lets go of each record that
    /// is due. The folder of records is had before the mark is laid,
    /// so a node that can keep none never says it does.
    pub(super) fn spoken_marked(&self, held: &dyn Fn() -> Vec<(String, String)>) -> io::Result<()> {
        let own = self.spoken_own()?;
        self.spoken_expired(now());
        if self.spoken_stands()? {
            return Ok(());
        }
        // Each read as the node's until now, so each stays so. One
        // with a record already keeps it: whoever wrote the line
        // kept that.
        for (id, said) in held() {
            let Ok(name) = safe(&id) else {
                continue;
            };
            if own.read(name)?.is_none() {
                own.write_whole(name, said.as_bytes())?;
            }
        }
        write_whole(&self.claims, KEEPS, &Value::from(now()))
    }

    /// Keeps `said` as what the line `id` says. Until a node says it
    /// keeps records none is asked of, so one that can't be kept
    /// then stops no line.
    pub(super) fn spoken_kept(&self, id: &str, said: &str) -> io::Result<()> {
        let name = safe(id)?;
        let kept = (self.spoken_own()).and_then(|own| own.write_whole(name, said.as_bytes()));
        let Err(error) = kept else {
            return Ok(());
        };
        if self.spoken_stands()? {
            Err(error)
        } else {
            Ok(())
        }
    }

    /// Whether the record of the line `id` holds `said`, or no node
    /// here has said it keeps records. A mark or a record that can't
    /// be read is an error, never a line with no record: asked
    /// again, it may read.
    pub(super) fn spoken_holds(&self, id: &str, said: &str) -> io::Result<bool> {
        if !self.spoken_stands()? {
            return Ok(true);
        }
        let Ok(name) = safe(id) else {
            return Ok(false);
        };
        let kept = self.spoken_own()?.read(name)?;
        Ok(kept.is_some_and(|kept| kept == said.as_bytes()))
    }

    /// Lets go of each record whose line was sent [`KEPT`] before
    /// `now` and is kept no longer, or that is named as no line is.
    /// A write still staged aside stays, and so does a record
    /// younger than that, since it is kept before its line is put.
    /// One that can't be let go stays for the next.
    pub(super) fn spoken_expired(&self, now: i64) {
        let Ok(own) = self.spoken_own() else {
            return;
        };
        let names = own.names().unwrap_or_default();
        let young = |name: &str| sent_at(name).is_some_and(|at| at >= now - KEPT);
        // A clock far ahead makes every record old, one kept this
        // moment with its line yet to be put among them: none goes
        // unless one of a line sent within the week is kept too, as
        // the copies hold themselves.
        if !names.iter().any(|(name, _)| young(name)) {
            return;
        }
        for (name, kind) in names {
            // A write stages under a dot, and is no record yet. A
            // line held past its week, as a hold that stands is,
            // keeps its record with it.
            let stays = name.starts_with('.')
                || young(&name)
                || (sent_at(&name).is_some() && self.message(&name).is_some());
            if kind == Kind::File && !stays {
                let _ = own.remove(&name);
            }
        }
    }
}
