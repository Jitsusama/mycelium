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
//! is a week old and its file is kept no longer. Nothing syncs one
//! to the disk, as nothing syncs a message, so one a power cut left
//! empty reads as a line with no record. A folder of records found
//! open to another account's writing is believed in nothing it
//! holds: until a node starts it is unread, and a node's start sets
//! it aside and makes one anew, holding none.
//!
//! What this rests on is held elsewhere: a fence shows its sessions
//! the claims read-only at most. The folder's own mode keeps other
//! accounts out, never a session of this account, and whoever
//! builds the fence sets and tests what it shows; nothing in this
//! tree does. A session with no fence writes a record as the node
//! does. The mark below is believed by its path at each ask, so
//! whoever can take it from the claims has every line under the
//! name read as the node's again: the fence holds that too.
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
use super::{Folders, day_of, now, safe, sent_at, write_whole};
use crate::store::folder::{Folder, Kind};
use crate::store::tidy::KEPT;
use crate::store::{NOTED_WITHIN, Unmarked};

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
    /// what it would hold can't be told. One missing is said by
    /// its path, with what makes it again.
    fn spoken_had(&self) -> io::Result<Folder> {
        let path = self.claims.join(OWN);
        let own = Folder::open(&path, &[]).map_err(|error| {
            if error.kind() != io::ErrorKind::NotFound {
                return error;
            }
            let missing = format!(
                "{} is missing, which only this machine's node's next start makes again",
                path.display()
            );
            io::Error::new(io::ErrorKind::NotFound, missing)
        })?;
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
    /// kept that. A line no record can be kept of never stops the
    /// mark, or a file named to that end would keep every other
    /// line read as the node's: one named as no file is, or too
    /// long to stage a write under, or stamped more than
    /// [`NOTED_WITHIN`] ahead of this clock, whose record would
    /// never be let go. It has no record, so it is none the node
    /// said, and how many were so is said. Any other fault keeping
    /// one leaves the mark unlaid, for the node to try again, so
    /// one that passes disowns no line. A folder the mark stands
    /// over that was missing is made again, holding none, and the
    /// log says so. One found open to another account's writing
    /// is set aside first ([`Self::spoken_set_aside`]), since the
    /// folder is given this account's bits alone as it is had here
    /// and all it then holds is believed.
    fn spoken_seeded(&self, held: &dyn Fn() -> Vec<(String, String)>) -> io::Result<()> {
        let path = self.claims.join(OWN);
        let stands = self.spoken_stands()?;
        let lost = std::fs::symlink_metadata(&path)
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
        self.spoken_set_aside(stands)?;
        let own = self.spoken_own()?;
        if stands {
            if lost {
                said!(
                    "the folder of records of what this machine's node said, {}, was \
                     missing though a node here keeps them: it is made again, holding \
                     none, so each line kept under that name before now is none the \
                     node said",
                    path.display()
                );
            }
            return Ok(());
        }
        let ahead = now() + NOTED_WITHIN;
        let mut unkept: Option<(usize, String)> = None;
        for (id, said) in held() {
            let kept = if sent_at(&id).is_some_and(|at| at > ahead) {
                let why = "it is stamped ahead of this clock";
                Err(io::Error::new(io::ErrorKind::InvalidInput, why))
            } else {
                safe(&id).and_then(|name| match own.read(name)? {
                    Some(_) => Ok(()),
                    None => own.write_whole(name, said.as_bytes()),
                })
            };
            match kept {
                Ok(()) => {}
                Err(error) if names_none(&error) => {
                    let first = unkept.get_or_insert_with(|| (0, format!("{id}: {error}")));
                    first.0 += 1;
                }
                Err(error) => return Err(error),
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

    /// Sets the folder of records aside where it is found open to
    /// another account's writing, or another account's own: whatever
    /// it holds may be that account's word, and narrowed where it
    /// stood each record in it would be proof from then on. It is
    /// moved whole to a name beside it that says when, for whoever
    /// looks into how it came to be so, and nothing here reads it
    /// again; the folder made after it holds none. The log says so,
    /// and where the mark `stands`, that each line kept under the
    /// name before now is none the node said. One that can't be
    /// moved stays as it is, unread, and the error says so.
    fn spoken_set_aside(&self, stands: bool) -> io::Result<()> {
        let path = self.claims.join(OWN);
        match Folder::open(&path, &[]) {
            Ok(found) if !found.own() => {}
            _ => return Ok(()),
        }
        let aside = self.claims.join(format!("{OWN}.set-aside-{}", now()));
        std::fs::rename(&path, &aside).map_err(|error| {
            let why = format!(
                "{} isn't this account's alone and couldn't be set aside: {error}",
                path.display()
            );
            io::Error::new(error.kind(), why)
        })?;
        let follows = if stands {
            ", so each line kept under that name before now is none the node said"
        } else {
            ""
        };
        said!(
            "the folder of records of what this machine's node said, {}, wasn't this \
             account's alone, so nothing it held is believed: it is set aside as {} and \
             made again, holding none{follows}",
            path.display(),
            aside.display()
        );
        Ok(())
    }

    /// Keeps `said` as what the line `id` says. Until a node says it
    /// keeps records none is asked of, so one that can't be kept
    /// then stops no line, and the folder is made where it is
    /// missing, never narrowed: one open to another account is
    /// left for a node's start to set aside, and holds no record
    /// of this line. Once one has, only a node's start makes it:
    /// one lost since is an error here, and so is a mark that can't
    /// be read. Those due are let go of first, at most hourly,
    /// since only a node that serves workers tidies: never the one
    /// kept here, whenever its line says it was sent.
    pub(super) fn spoken_kept(&self, id: &str, said: &str) -> io::Result<()> {
        let name = safe(id)?;
        if self.spoken_stands()? {
            if self.spoken_due() {
                self.spoken_expired(now());
            }
            return self.spoken_had()?.write_whole(name, said.as_bytes());
        }
        let missing = |error: &io::Error| error.kind() == io::ErrorKind::NotFound;
        let own = match self.spoken_had() {
            Err(error) if missing(&error) => self.spoken_own(),
            had => had,
        };
        let _ = own.and_then(|own| own.write_whole(name, said.as_bytes()));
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
    /// top of `messages` or in its day's folder, whatever it
    /// holds: a record stays while its line's file does, readable
    /// or not. An error where either look couldn't be made, which
    /// says neither.
    fn spoken_of_a_file(messages: &Folder, id: &str) -> io::Result<bool> {
        let file = format!("{id}.json");
        if messages.stamp(&file)?.is_some() {
            return Ok(true);
        }
        let Some(day) = sent_at(id).and_then(day_of) else {
            return Ok(false);
        };
        match messages.folder(&day) {
            Ok(day) => Ok(day.stamp(&file)?.is_some()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Lets go of each record whose line was sent [`KEPT`] before
    /// `now` and whose file is kept no longer, of each named as no
    /// line is, and of each write staged aside over [`STAGED_KEPT`]
    /// ago, which only a writer that died leaves. A record younger
    /// than its week stays, since it is kept before its line is
    /// put; one under an id stamped more than [`NOTED_WITHIN`]
    /// ahead of `now` is no younger for it, since whoever lays a
    /// file chooses its id, and goes as an old one does. One that
    /// can't be let go stays for the next, and so does one whose
    /// line's file couldn't be looked for, as where the messages
    /// can't be opened: a look that couldn't be made is no proof
    /// the file went.
    pub(super) fn spoken_expired(&self, now: i64) {
        let Ok(own) = self.spoken_had() else {
            return;
        };
        let messages = self.folder("messages");
        let filed = |id: &str| {
            (messages.as_ref()).map_or(true, |messages| {
                Self::spoken_of_a_file(messages, id).unwrap_or(true)
            })
        };
        let names = own.names().unwrap_or_default();
        let young = |name: &str| {
            sent_at(name).is_some_and(|at| at >= now - KEPT && at <= now + NOTED_WITHIN)
        };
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
                young(&name) || (sent_at(&name).is_some() && filed(&name))
            };
            if kind == Kind::File && !stays {
                let _ = own.remove(&name);
            }
        }
    }
}

/// Whether `error` is of a name no record can ever be kept under: one
/// that is safe as no file's, or too long once a write stages it.
fn names_none(error: &io::Error) -> bool {
    use io::ErrorKind::{InvalidFilename, InvalidInput};
    matches!(error.kind(), InvalidInput | InvalidFilename)
}
