//! The node saying its receptors' climbs on their networks (`stimuli`):
//! as the receptor's own cell, `<source>@<machine>`, which only this node
//! speaks as. A client can't send as a name with `@` in it, a link never
//! carries a receptor's, and a message from a receptor's name is served
//! only when this node said it this run. Its own name,
//! `mycelium@<machine>`, is held the same way on this machine, but for
//! a finding that answers nothing, which a link and a share write by
//! paths of their own: that is taken where the store's record of what
//! the node said holds it ([`Store::spoke`]), which each of them keeps
//! before it writes, as the node does of each line under its name. A
//! link sends on a line under that name only where the record holds
//! it too, and one carried in to the machine whose node it names is
//! kept and wakes no parked seat. What reads the store's folder
//! itself, as a session does, isn't the node's to vouch for.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use jiff::Timestamp;
use serde_json::Value;

use super::Shared;
use crate::mesh::{self, digest};
use crate::record::{Intent, Message};
use crate::stimuli::{Signals, Table, speaks_as_receptor};
use crate::store::Store;
use crate::wire::Draft;

/// How many lines refused under the node's own name a run says in its
/// log, so a folder filled with them fills no log.
const REFUSALS_SAID: usize = 16;

/// How much of a refused line's sender and id the log says, since
/// whoever laid the line chose both.
const SAID_MOST: usize = 80;

/// What the node said this run under a name only it speaks as: each
/// line's id with a digest of all it said, so a file rewritten under an
/// id the node said reads as another hand's.
#[derive(Debug, Default)]
pub(super) struct Spoken(HashMap<String, blake3::Hash>);

impl Spoken {
    /// The ids of the lines it said.
    #[cfg(test)]
    pub(super) fn iter(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }
}

/// The lines the node refused under a name only it speaks as, and what
/// of them it said in its log.
#[derive(Debug, Default)]
pub(super) struct Refused {
    /// Their ids, so reading the store whole skips each.
    ids: HashSet<String>,
    /// How many under the node's own name the log was told of, each
    /// by itself.
    said: usize,
    /// Those under the node's own name found as it first read the
    /// store whole, until the log is told of them together.
    held: Held,
    /// Whether that first read has ended.
    read: bool,
    /// Whether the log was told that a record couldn't be read.
    unsure: bool,
    /// How far this run got in saying to the store that it keeps
    /// records.
    marked: Marked,
    /// The lines under the node's name found as it first tried to,
    /// each by its id and digest, until it has: a later try gives
    /// the store these and reads no line again.
    seed: Option<Vec<(String, String)>>,
    /// The lines the node itself said under its own name before it
    /// has, each by its id and digest, the newest [`SINCE_KEPT`]: a
    /// try gives the store these too, since the list of the lines
    /// held may be made before such a line is put, and a record
    /// kept before the mark stands may fail with nothing said.
    since: std::collections::VecDeque<(String, String)>,
}

/// How many of the lines a node said under its own name it holds for
/// its next try at saying it keeps records: far more than a node says
/// in the ten minutes between two tries.
const SINCE_KEPT: usize = 4096;

/// How often a node that couldn't say it keeps records tries again:
/// its store is read whole again only as a watch misses a change,
/// which may be never.
pub(super) const MARKS_EVERY: Duration = Duration::from_secs(10 * 60);

/// How far a run got in saying to the store that its node keeps a
/// record of each line under its name.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Marked {
    /// It hasn't tried.
    #[default]
    Untried,
    /// It tried and couldn't, so it tries again each [`MARKS_EVERY`]
    /// and at the next read of its store whole.
    Failed,
    /// It has.
    Laid,
}

/// The lines under the node's own name that it held when it started:
/// how many, and the first's sender and id as the log is given them.
#[derive(Debug, Default)]
struct Held {
    count: usize,
    first: Option<(String, String)>,
}

impl Refused {
    /// Counts the line `id` from `from`, first refused now under the
    /// node's own name, and answers its number among those the log is
    /// told of each by itself, or nothing. One found `reading` the
    /// store whole for the first time is, as a rule, what the node
    /// said in an earlier run and vouches for no longer: it is kept
    /// for [`Shared::held_said`] to say with the rest of that read,
    /// so a start among many spends none of the [`REFUSALS_SAID`].
    /// When a line came is what the node saw, never what its id says.
    fn tells(&mut self, from: &str, id: &str, reading: bool) -> Option<usize> {
        if reading && !self.read {
            self.held.count += 1;
            self.held.first.get_or_insert_with(|| (cut(from), cut(id)));
            return None;
        }
        (self.said < REFUSALS_SAID).then(|| {
            self.said += 1;
            self.said
        })
    }
}

/// The first of `said` the log is given, with nothing in it that could
/// start a line of its own.
fn cut(said: &str) -> String {
    let cut: String = said.chars().take(SAID_MOST).collect();
    cut.escape_debug().to_string()
}

impl<S: Store + Clone + Send + Sync + 'static> Shared<S> {
    /// Says each receptor's climb the person's table names, as the
    /// receptors are judged again, until the node ends.
    pub(super) async fn signal_receptors(self) {
        let (table, why) = Table::read(self.stimuli.as_deref(), &self.runs.declarers);
        if let Some(why) = why {
            said!("mycelium: {why}");
        }
        let mut told = self.said.receptors.subscribe();
        let mut signals = Signals::default();
        loop {
            let held: BTreeMap<_, _> = self
                .receptors
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            for draft in signals.after(&held, &table, &self.machine, Timestamp::now()) {
                if let Err(why) = self.speak(&draft) {
                    said!("mycelium: {} couldn't be said: {why}", draft.from);
                }
            }
            if told.changed().await.is_err() {
                return;
            }
        }
    }

    /// Holds `body`, a line the node is about to write under a name
    /// only it speaks as, as its own: its id with all it says. One
    /// under its own name is kept in the store's record too, so a
    /// link sends it on.
    pub(super) fn vouch(&self, body: &Value) -> Result<Message, String> {
        let unread = || "the message didn't read back".to_owned();
        let message = mesh::message(body).ok_or_else(unread)?;
        let said = digest(&message).ok_or_else(unread)?;
        if self.reads_as_itself(&message.from) {
            self.said_since(&message.id, &said.to_hex());
            (self.store.keep_spoken(&message.id, &said.to_hex()))
                .map_err(|error| format!("its record couldn't be kept: {error}"))?;
        }
        self.spoken
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
            .insert(message.id.clone(), said);
        Ok(message)
    }

    /// Holds the line `id`, which the node is about to say under its
    /// own name with the digest `said`, for its next try at saying it
    /// keeps records, where it hasn't yet: held before its record is
    /// kept, so a try that lists the lines held as this one is said
    /// misses neither.
    fn said_since(&self, id: &str, said: &str) {
        let mut refused = self
            .refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if refused.marked == Marked::Laid {
            return;
        }
        if refused.since.len() == SINCE_KEPT {
            refused.since.pop_front();
        }
        refused.since.push_back((id.to_owned(), said.to_owned()));
    }

    /// Writes one of its receptors' signals to the store, vouched for
    /// first, so the store's change brings it back as this node's own.
    pub(super) fn speak(&self, draft: &Draft) -> std::io::Result<()> {
        let (id, body) = mesh::written(draft, std::process::id());
        self.vouch(&body).map_err(std::io::Error::other)?;
        self.store.put_message(&id, &body).map(drop)
    }

    /// Sends what the node says under its own name, vouched for first
    /// as a receptor's signal is. A client's message and a worker's
    /// never come this way, so neither is vouched for.
    pub(super) fn say(&self, draft: &Draft) -> Result<Message, String> {
        let (id, body) = self.drafted(draft)?;
        self.vouch(&body)?;
        self.put(&id, &body)
    }

    /// Whether `from` reads as this node's own name: `mycelium` before
    /// its `@` once case, digits and punctuation are set aside, as a
    /// receptor's name is read, and this machine after it, whatever its
    /// case and with all but its letters and digits set aside
    /// ([`crate::stimuli::speaks_as_node`]).
    fn reads_as_itself(&self, from: &str) -> bool {
        crate::stimuli::speaks_as_node(from, &self.machine)
    }

    /// Whether `message`, kept as the file `id` and landed now, is
    /// one the node takes: any but one from a
    /// receptor's name or its own, which it takes only when it said it
    /// this run and the line still says all it said. One kind under its
    /// own name is taken unsaid by this node, since a link and a share
    /// write it by paths of their own: a finding that answers nothing,
    /// replaces nothing, ends no hold, crosses no realm and invites
    /// nobody, which starts no turn and wakes no seat, where the
    /// store's record of what the node said holds all the line says
    /// ([`Store::spoke`]). One it refuses is remembered, so reading
    /// the store whole skips it, and one under its own name is said
    /// in the log, the first few of a run. One such whose words
    /// name another id than its file's is none it said
    /// ([`Self::names_its_file`]).
    pub(super) fn takes_kept(&self, id: &str, message: &Message) -> bool {
        self.names_its_file(id, message, false) && self.judges(message, false)
    }

    /// Whether `message`, kept under the id its words name, is one
    /// the node takes, as [`Self::takes_kept`] judges it.
    #[cfg(test)]
    pub(super) fn takes(&self, message: &Message) -> bool {
        self.takes_kept(&message.id, message)
    }

    /// Whether `message`, kept as the file `id` and found reading
    /// the store whole, is one the node takes, as
    /// [`Self::takes_kept`] judges one that landed. One under its
    /// own name refused in the node's first such read is said with
    /// the rest of that read, by [`Self::held_said`].
    pub(super) fn takes_read_kept(&self, id: &str, message: &Message) -> bool {
        self.names_its_file(id, message, true) && self.judges(message, true)
    }

    /// Whether `message`, kept as the file `id`, is one the node
    /// goes on to judge: any but one from a receptor's name or its
    /// own whose words name another id than its file's. What the
    /// node said this run and the store's record are each of an id
    /// with all its line says, and a link asks the record by the
    /// file's id, so a copy of such a line laid under another file
    /// name would be taken again as that line once the node held
    /// the first no longer. It is none the node said: it is
    /// remembered by its file's id, so reading the store whole
    /// skips it, the id its words name is left to the line kept
    /// under it, and one under the node's own name is said in the
    /// log as any refused so is.
    fn names_its_file(&self, id: &str, message: &Message, reading: bool) -> bool {
        let own = self.reads_as_itself(&message.from);
        if message.id == id || !(own || speaks_as_receptor(&message.from)) {
            return true;
        }
        self.refuses(id, &message.from, own, reading);
        false
    }

    /// Remembers the line kept as `id`, from `from`, as refused, and
    /// says so in the log where it is under the node's `own` name
    /// and among the first few of a run.
    fn refuses(&self, id: &str, from: &str, own: bool, reading: bool) {
        let nth = {
            let mut refused = self
                .refused
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let first = refused.ids.insert(id.to_owned());
            (first && own)
                .then(|| refused.tells(from, id, reading))
                .flatten()
        };
        if let Some(nth) = nth {
            let more = if nth == REFUSALS_SAID {
                "; it says no more of these this run"
            } else {
                ""
            };
            said!(
                "mycelium: a line kept as from {}, which only this node speaks as, isn't \
                 one it said this run as it is kept, so the node takes none of it: {}{more}",
                cut(from),
                cut(id)
            );
        }
    }

    /// Ends the node's first read of the store whole: the log is told,
    /// together, of the lines under its own name refused in it, by
    /// their number and the first's sender and id. Any read after
    /// says nothing here.
    pub(super) fn held_said(&self) {
        let held = {
            let mut refused = self
                .refused
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if refused.read {
                return;
            }
            refused.read = true;
            std::mem::take(&mut refused.held)
        };
        if let Some((from, id)) = held.first {
            said!(
                "mycelium: lines kept as from {from}, which only this node speaks as, that \
                 it held when it started: {}, the first {id}; it said none of them this \
                 run, so it takes none",
                held.count
            );
        }
    }

    /// Whether `message` is one the node takes, found `reading` the
    /// store whole or as it landed.
    fn judges(&self, message: &Message, reading: bool) -> bool {
        let own = self.reads_as_itself(&message.from);
        let unasked = message.intent == Some(Intent::Finding)
            && message.re.is_none()
            && message.supersedes.is_none()
            && message.for_realm.is_none()
            && message.invite.is_none()
            && !message.ends_hold;
        if !(own || speaks_as_receptor(&message.from)) {
            return true;
        }
        let whole = digest(message);
        let said = self
            .spoken
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
            .get(&message.id)
            .copied();
        if said.is_some() && said == whole {
            return true;
        }
        // A link's and a share's, by the record each keeps of its own.
        if let (true, Some(whole)) = (own && unasked, whole) {
            match self.store.spoke(&message.id, &whole.to_hex()) {
                Ok(true) => return true,
                Ok(false) => {}
                Err(error) => return self.unsure(&message.id, &error),
            }
        }
        self.refuses(&message.id, &message.from, own, reading);
        false
    }

    /// Says, once a run, that the store couldn't tell whether its
    /// record holds the line `id`, kept under this node's name, and
    /// answers that the line isn't taken. It isn't held as refused
    /// either, so it is judged again when the store is next read
    /// whole, when the record may read: as a watch that missed a
    /// change brings, or the node's next start, and no sooner, since
    /// nothing tells the node of a record that reads again.
    fn unsure(&self, id: &str, error: &std::io::Error) -> bool {
        let first = {
            let mut refused = self
                .refused
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            !std::mem::replace(&mut refused.unsure, true)
        };
        if first {
            said!(
                "mycelium: couldn't read whether this node said {}, a line kept under its \
                 own name, so it isn't taken, and is judged again only when this node \
                 next reads its store whole, as at a watch that missed a change or as \
                 it starts: {error}; it says no more of these this run",
                cut(id)
            );
        }
        false
    }

    /// Says to the store, as the node first reads its store whole,
    /// that it keeps a record of each line it says under its own
    /// name ([`Store::keeps_spoken`]), giving it each line kept
    /// under that name now, should this be the first node here to
    /// say so. A line the node says before then has its record all
    /// the same. One that can't say so runs on, says once what the
    /// store reads by until it can, and tries again each
    /// [`MARKS_EVERY`] ([`Shared::keeps_spoken_yet`]) and at each
    /// read of its store whole, saying so when it has. The lines
    /// held are read once a run, at the first try, since every
    /// line the store holds is opened for it: where the store
    /// asks for them, or once it has failed without asking, so a
    /// try that passes lists none laid since the first. A
    /// later try gives those again, with each the node itself said
    /// under its name since, so a fault that passes disowns none
    /// of its own. One another hand kept under the name since has
    /// only the record its writer kept, a link's and a share's
    /// among them. A line held that couldn't be read at that first
    /// try is given no record and never stops the mark, or a file
    /// laid to that end would keep every line read as the node's:
    /// how many were so is said.
    pub(super) fn keeps_spoken(&self) {
        let refused = || {
            self.refused
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        let marked = |now: Option<Marked>| {
            let mut refused = refused();
            let before = refused.marked;
            refused.marked = now.unwrap_or(before);
            if refused.marked == Marked::Laid {
                refused.seed = None;
                refused.since.clear();
            }
            before
        };
        if marked(None) == Marked::Laid {
            return;
        }
        let held = || {
            let seed = refused().seed.clone();
            let mut seed = seed.unwrap_or_else(|| self.held_as_itself());
            let mut refused = refused();
            refused.seed.get_or_insert_with(|| seed.clone());
            seed.extend(refused.since.iter().cloned());
            seed
        };
        let kept = self.store.keeps_spoken(&held);
        if kept.is_err() && refused().seed.is_none() {
            // The store failed before it asked for the lines held.
            let seed = self.held_as_itself();
            refused().seed.get_or_insert(seed);
        }
        let now = if kept.is_ok() {
            Marked::Laid
        } else {
            Marked::Failed
        };
        match (marked(Some(now)), kept) {
            (Marked::Failed, Ok(())) => {
                said!("mycelium: this node now keeps a record of the lines under its own name");
            }
            (Marked::Untried, Err(unmarked)) => {
                let follows = if unmarked.open {
                    "none here said so before, so each line kept under that name on this \
                     machine is read as the node's and sent on, one a session laid among them"
                } else {
                    "one here said so before, or whether one did can't be read, so no line \
                     kept under that name is taken or sent on, and this node says none \
                     under it"
                };
                said!(
                    "mycelium: this node couldn't say it keeps a record of the lines under \
                     its own name; {follows}, until it can, which it tries again each ten \
                     minutes and each time it reads its store whole: {}",
                    unmarked.error
                );
            }
            _ => {}
        }
    }

    /// Each line the store holds under this node's own name, by its
    /// id and digest: every line it holds is opened for it. How many
    /// couldn't be read is said, since one of them under this node's
    /// name is given no record as the mark is first laid.
    fn held_as_itself(&self) -> Vec<(String, String)> {
        let mut unread: Option<(usize, String)> = None;
        let mut held = Vec::new();
        for id in self.store.message_ids(0) {
            let message = self.store.message(&id).as_ref().and_then(mesh::message);
            match message {
                Some(message) if self.reads_as_itself(&message.from) => {
                    if let Some(said) = digest(&message) {
                        held.push((id, said.to_hex().to_string()));
                    }
                }
                Some(_) => {}
                None => unread.get_or_insert_with(|| (0, cut(&id))).0 += 1,
            }
        }
        if let Some((many, first)) = unread {
            said!(
                "mycelium: couldn't read {many} of the lines held as this node first \
                 listed those under its own name to keep a record of each, the first \
                 {first}; one of them under that name has no record, so it is none the \
                 node said"
            );
        }
        held
    }

    /// Tries again by the clock to say this node keeps a record of
    /// the lines under its own name, where it couldn't as it read
    /// its store whole, until it has: a store is read whole again
    /// only as a watch misses a change, which may be never. Ends
    /// once it is said.
    pub(super) async fn keeps_spoken_yet(self) {
        let mut every = super::ticking(MARKS_EVERY);
        loop {
            every.tick().await;
            let marked = {
                let refused = self
                    .refused
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                refused.marked
            };
            match marked {
                Marked::Laid => return,
                Marked::Untried => {}
                Marked::Failed => {
                    let again = self.clone();
                    // A try that panicked is made again at the next.
                    let _ = tokio::task::spawn_blocking(move || again.keeps_spoken()).await;
                }
            }
        }
    }

    /// The ids of the messages from a receptor's name or its own it
    /// refused.
    pub(super) fn refused_ids(&self) -> HashSet<String> {
        self.refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ids
            .clone()
    }
}
