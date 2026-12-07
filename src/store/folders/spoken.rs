//! What this machine's node itself said under its own name.
//!
//! Only the node says a line under its name, yet a file's name and
//! words say nothing of who put it in `messages/`, and any session
//! of the node's account may lay one there, one held in a fence
//! among them. So before such a line is put, the node, and a link
//! and a share that say one, keep the digest of all it says in a
//! folder of the account's alone beside the claims, `spoken-own/`.
//! A line kept under the node's name whose record doesn't hold what
//! the line says is none the node said. A record goes once its line
//! is a week old and its file is kept no longer.
//!
//! What this rests on is held elsewhere: a fence shows its sessions
//! the claims read-only at most. The folder's own mode keeps other
//! accounts out, never a session of this account, and whoever
//! builds the fence sets and tests what it shows; nothing in this
//! tree does. A session with no fence writes a record as the node
//! does.
//!
//! A node from before keeps no record, and an end of this build may
//! answer beside one, as where a machine's build is ahead of its
//! node's. So a node that keeps records says so, by a mark among
//! the claims, in its first read of the lines kept, and until the
//! mark stands every line under the node's name is read as its own,
//! as it was before. The node that first lays the mark keeps a
//! record of each such line held then, whoever laid it, so none
//! said before it is disowned.
//!
//! A record speaks for one id and all its line says, for as long as
//! it is kept: a file laid again under that id, saying the same, is
//! the node's line again, which says nothing the node didn't.

use std::io;

use serde_json::Value;

use super::laid::STAGED_KEPT;
use super::{Folders, moved, now, safe, sent_at, write_whole};
use crate::store::Unmarked;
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
    /// account's alone: asked for by a node as it starts, and by
    /// whoever keeps a record before any node has said it keeps
    /// them.
    fn spoken_own(&self) -> io::Result<Folder> {
        Folder::own_at(&self.claims.join(OWN))
    }

    /// The folder of records as it stands, never made: one that is
    /// missing, or isn't this account's alone, is an error, since
    /// what it would hold can't be told.
    fn spoken_had(&self) -> io::Result<Folder> {
        let path = self.claims.join(OWN);
        let own = Folder::open(&path, &[])?;
        if own.own() {
            return Ok(own);
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} isn't this account's alone", path.display()),
        ))
    }

    /// Whether a node here has said it keeps records: the mark is
    /// read by its path, as each mark among the claims is, and
    /// never through a link. Anything in its place but a plain
    /// file, or a place that can't be looked at, is an error: it
    /// can't be told.
    fn spoken_stands(&self) -> io::Result<bool> {
        let path = self.claims.join(KEEPS);
        match std::fs::symlink_metadata(&path) {
            Ok(found) if found.is_file() => Ok(true),
            Ok(_) => Err(io::Error::other(format!(
                "{} isn't a plain file",
                path.display()
            ))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Says a node that keeps records runs here, as
    /// [`crate::store::Store::keeps_spoken`] says, and lets go of
    /// each record that is due. The folder of records is had before
    /// the mark is laid, so a node that can keep none never says it
    /// does.
    pub(super) fn spoken_marked(
        &self,
        held: &dyn Fn() -> Vec<(String, String)>,
    ) -> Result<(), Unmarked> {
        let marked = self.spoken_seeded(held);
        self.spoken_expired(now());
        marked.map_err(|error| Unmarked {
            open: matches!(self.spoken_stands(), Ok(false)),
            error,
        })
    }

    /// Has the folder of records, and where no mark stands yet,
    /// keeps a record of each line `held` gives and lays the mark.
    /// Each was read as the node's until now, so each stays so; one
    /// with a record already keeps it, since whoever wrote the line
    /// kept that. A line whose record can't be kept never stops the
    /// mark, or a file named to that end would keep every other
    /// line read as the node's: it has no record, so it is none the
    /// node said, and how many were so is said.
    fn spoken_seeded(&self, held: &dyn Fn() -> Vec<(String, String)>) -> io::Result<()> {
        let own = self.spoken_own()?;
        if self.spoken_stands()? {
            return Ok(());
        }
        let mut unkept: Option<(usize, String)> = None;
        for (id, said) in held() {
            let kept = safe(&id).and_then(|name| match own.read(name)? {
                Some(_) => Ok(()),
                None => own.write_whole(name, said.as_bytes()),
            });
            if let Err(error) = kept {
                let first = unkept.get_or_insert_with(|| (0, format!("{id}: {error}")));
                first.0 += 1;
            }
        }
        write_whole(&self.claims, KEEPS, &Value::from(now()))?;
        if let Some((many, first)) = unkept {
            said!(
                "couldn't keep a record of {many} lines held under this machine's node's \
                 name as its node first said it keeps them, so each is read as none the \
                 node said, first {}",
                crate::declared::controls_escaped(&first)
            );
        }
        Ok(())
    }

    /// Keeps `said` as what the line `id` says. Until a node says it
    /// keeps records none is asked of, so one that can't be kept
    /// then stops no line, and the folder is made where it is
    /// missing. Once one has, only a node's start makes the folder:
    /// one lost since is an error here, and so is a mark that can't
    /// be read.
    pub(super) fn spoken_kept(&self, id: &str, said: &str) -> io::Result<()> {
        let name = safe(id)?;
        if self.spoken_stands()? {
            return self.spoken_had()?.write_whole(name, said.as_bytes());
        }
        let _ = (self.spoken_own()).and_then(|own| own.write_whole(name, said.as_bytes()));
        Ok(())
    }

    /// Whether the record of the line `id` holds `said`, or no node
    /// here has said it keeps records. No record holds a digest of
    /// nothing, as a line that reads as no message has. A mark, a
    /// folder or a record that can't be read is an error, never a
    /// line with no record: asked again, it may read. Asking makes
    /// nothing.
    pub(super) fn spoken_holds(&self, id: &str, said: &str) -> io::Result<bool> {
        if !self.spoken_stands()? {
            return Ok(true);
        }
        let Ok(name) = safe(id) else {
            return Ok(false);
        };
        let kept = self.spoken_had()?.read(name)?;
        Ok(!said.is_empty() && kept.is_some_and(|kept| kept == said.as_bytes()))
    }

    /// Whether the file of the message `id` is kept still, at the
    /// top of the messages or in its day's folder, whatever it
    /// holds: a record stays while its line's file does, readable
    /// or not.
    fn spoken_of_a_file(&self, id: &str) -> bool {
        let file = format!("{id}.json");
        self.folder("messages").is_ok_and(|messages| {
            messages.holds(&file) || moved(&messages, id).is_some_and(|day| day.holds(&file))
        })
    }

    /// Lets go of each record whose line was sent [`KEPT`] before
    /// `now` and whose file is kept no longer, of each named as no
    /// line is, and of each write staged aside over [`STAGED_KEPT`]
    /// ago, which only a writer that died leaves. A record younger
    /// than its week stays, since it is kept before its line is
    /// put. One that can't be let go stays for the next.
    pub(super) fn spoken_expired(&self, now: i64) {
        let Ok(own) = self.spoken_had() else {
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
        let fresh = |name: &str| {
            let stamp = own.stamp(name).ok().flatten();
            stamp.is_none_or(|stamp| stamp.modified_millis() >= now - STAGED_KEPT)
        };
        for (name, kind) in names {
            // A write stages under a dot, and is no record yet. A
            // line held past its week, as a hold that stands is,
            // keeps its record with it.
            let stays = if name.starts_with('.') {
                fresh(&name)
            } else {
                young(&name) || (sent_at(&name).is_some() && self.spoken_of_a_file(&name))
            };
            if kind == Kind::File && !stays {
                let _ = own.remove(&name);
            }
        }
    }
}
