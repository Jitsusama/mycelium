//! A worker's session standing through its program's start-again. A
//! hold outlives the program it runs and starts it again in place: the
//! new program is the same session, on a new connection. Were its
//! presence and its leases let go as the old connection closed, every
//! peer would read the session as gone and its files as free until it
//! came back. So where the closing connection's process ran in a hold
//! this node still keeps, what it held stands: until a process in that
//! hold presents, when the same session takes it over as it stands and
//! another ends it, or until the hold ends or parks, since a parked
//! hold runs no program to start again. No timer lets it go, and a
//! session in no hold is let go as its connection closes. Nor does
//! one stand whose hold was asked to end, which starts nothing again.
//!
//! A park is no end where the session said so: one whose last word
//! was that it parked is there to be woken, so its presence is kept
//! while its hold stays parked, its leases let go, and it stands as
//! one whose connection closed until the program its hold wakes
//! takes it over or the hold ends ([`Present::keeps`]). The node
//! marks which it kept beside the hold, so a node started after it
//! takes the presence up again ([`Holdings::take_up_kept`]).
//!
//! A program below a hold decides how often it connects, presents and
//! hangs up, so what the log says of a presence that stands, and of
//! one let go as another session presents, is each said once a minute
//! a node, the rest by their count ([`Holdings::say_paced`]). One let
//! go as its hold ends or parks is said each time.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::Shared;
use super::watch::Leaving;
use super::{Holdings, Present, Processes};
use crate::store::Store;

/// The wake files of the holds kept in `held` whose holders run and
/// which aren't parked or asked to end, as each names its hold to a
/// presence ([`super::own::wake_of`]): those that may start a program
/// again.
fn living(held: &Path) -> HashSet<String> {
    crate::hold::held(held)
        .iter()
        .filter(|one| !one.parked && !ending(held, one))
        .filter_map(|one| crate::hold::wake(held, &one.id).to_str().map(str::to_owned))
        .collect()
}

/// The wake files of the holds kept in `held` that are parked, their
/// holders running and no end asked of them: those that start a
/// program again only once they are woken.
fn parked(held: &Path) -> HashSet<String> {
    crate::hold::held(held)
        .iter()
        .filter(|one| one.parked && !ending(held, one))
        .filter_map(|one| crate::hold::wake(held, &one.id).to_str().map(str::to_owned))
        .collect()
}

/// The file, beside the hold `wake` wakes, that names the session
/// whose presence the node keeps while that hold is parked: the
/// node's own word, in a folder of its own, of which presence it
/// kept, so one that starts after it takes up that one and no other.
fn kept_for(wake: &str) -> PathBuf {
    Path::new(wake).with_extension("kept")
}

/// Whether the presence `body` is one to keep for the parked hold
/// `wake` wakes: its session's last word was that it parked, not that
/// it ended, and the node named that hold as what wakes it.
fn says_parked(body: &Value, wake: &str) -> bool {
    super::parked(body)
        && body.get("ended").is_none_or(Value::is_null)
        && body.get("wake").and_then(Value::as_str) == Some(wake)
}

/// Whether an end was asked of the hold `one` kept in `held`: its
/// mark is written before its program is told, and names that program.
/// The holder leaves a mark that names its run until its record has
/// gone, so the program's hang-up finds one or the other, whichever
/// of the node and the holder takes the program's end first. A mark
/// naming another run was left from it, and says nothing of this one.
/// A holder ended by a signal of its own writes no mark, so what
/// hangs up then stands until the record goes.
fn ending(held: &Path, one: &crate::hold::Held) -> bool {
    crate::hold::read_small(&crate::hold::ending(held, &one.id))
        .is_some_and(|said| said.trim().parse() == Ok(one.pid))
}

/// Takes away the mark that the node keeps the presence of `session`
/// for the hold `wake` wakes, where it names that session.
fn unmark(wake: &str, session: &str) {
    let mark = kept_for(wake);
    if crate::hold::read_small(&mark).is_some_and(|said| said.trim() == session) {
        let _ = fs::remove_file(mark);
    }
}

/// What a program below a hold can have the node's log say as often
/// as it connects, each said at a pace of its own, so a minute of one
/// hides none of the other.
#[derive(Clone, Copy)]
enum Paced {
    /// A presence stands as its connection closes.
    Stood,
    /// One that stood is let go as another session presents in its
    /// hold.
    Presented,
    /// One kept for a parked hold couldn't be said as this node's own.
    Refused,
}

impl Paced {
    /// When the log last said one of this kind, of those `held` keeps.
    const fn pace(self, held: &mut super::Held) -> &mut super::watch::Left {
        match self {
            Self::Stood => &mut held.stood_said,
            Self::Presented => &mut held.presented_said,
            Self::Refused => &mut held.refused_said,
        }
    }

    /// What the log's count says so many more of them did.
    const fn many(self) -> &'static str {
        match self {
            Self::Stood => "of this node's workers' presences stood past their connections' close",
            Self::Presented => {
                "of this node's workers' presences that stood were let go as another \
                 session presented in their hold"
            }
            Self::Refused => "of the presences this node kept for parked holds weren't taken up",
        }
    }
}

impl Holdings {
    /// Says `line` in the log, at the pace of its kind: once a minute
    /// a node, whatever the sessions, and those that went unsaid by
    /// their count and `last`, which names the last of them, once
    /// that minute is over, as a watch that left is said
    /// ([`super::watch::Left`]).
    fn say_paced(&self, kind: Paced, last: &str, line: &str) {
        let now = tokio::time::Instant::now();
        let leaving = kind.pace(&mut self.lock()).says(now, last);
        let many = kind.many();
        match leaving {
            Leaving::Said => said!("{line}"),
            Leaving::Later(over) => {
                let holdings = self.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(over).await;
                    let now = tokio::time::Instant::now();
                    let unsaid = kind.pace(&mut holdings.lock()).over(now);
                    if let Some((unsaid, last)) = unsaid {
                        said!("{unsaid} more {many} in the minute now over, the last of {last}");
                    }
                });
            }
            Leaving::Counted => {}
        }
    }

    /// Lets go each session that stands whose hold has ended or
    /// parked, as what is held here changes and each minute after,
    /// since a holder that ended without letting its hold go says
    /// nothing. Nothing is read where none stands, and a held folder
    /// that can't be read ends nothing, since every hold would read as
    /// gone.
    pub(in crate::node) fn let_go_ended<S: Store>(&self, shared: &Shared<S>) {
        self.take_up_kept(shared, None);
        let standing: Vec<(u64, i32, Option<String>)> = (self.lock().connections.iter())
            .filter(|(_, connection)| connection.stands)
            .map(|(id, connection)| (*id, connection.pid, connection.wake.clone()))
            .collect();
        if standing.is_empty() || fs::read_dir(&shared.held).is_err() {
            return;
        }
        let living = living(&shared.held);
        for (id, pid, wake) in standing {
            if wake.as_ref().is_some_and(|wake| living.contains(wake)) {
                continue;
            }
            let stood = Present {
                shared,
                holdings: self,
                id,
                pid,
                started: None,
            };
            if stood.keeps(wake.as_deref()) {
                continue;
            }
            if let Some(session) = stood.let_go() {
                // A hold ends once, so each is said.
                said!(
                    "a worker's presence of {session}, which stood since its connection \
                     closed, is let go: the hold it ran in has ended or parked"
                );
            }
        }
    }

    /// Stands a connection for each presence this node's account kept
    /// for a parked hold ([`Present::keeps`]) that no connection here
    /// holds, as after the node started again: for the hold `wake`
    /// wakes alone, or for every hold. The presence is said again as
    /// this process's own, so it is this node's to let go, and stands
    /// as one whose connection closed: the program its hold wakes takes
    /// it over, and it goes when the hold ends. A mark whose presence
    /// says otherwise, or is gone from a whole reading, is taken away;
    /// one whose presence can't be read yet, or can't be said yet, as
    /// while the node that kept it still runs, is left for the next
    /// look, and said at a pace.
    fn take_up_kept<S: Store>(&self, shared: &Shared<S>, wake: Option<&str>) {
        let marks: Vec<PathBuf> = match wake {
            Some(wake) => vec![kept_for(wake)],
            None => fs::read_dir(&shared.held)
                .map(|held| held.filter_map(Result::ok).map(|one| one.path()).collect())
                .unwrap_or_default(),
        };
        for mark in marks {
            if mark.extension().is_none_or(|kind| kind != "kept") {
                continue;
            }
            let Some(session) = crate::hold::read_small(&mark) else {
                continue;
            };
            let session = session.trim();
            let held = (self.lock().connections.values())
                .any(|one| (one.holding.as_ref()).is_some_and(|its| its.session == session));
            let Some(wake) = mark.with_extension("wake").to_str().map(str::to_owned) else {
                continue;
            };
            if held {
                continue;
            }
            let reading = shared.store.reading();
            let found = (reading.presences.iter())
                .find(|one| one.elsewhere.is_none() && one.session == session);
            let taken = found
                .filter(|one| says_parked(&one.body, &wake))
                .and_then(|one| {
                    let (holding, _) = super::holding::judged(&one.body).ok()?;
                    (shared.store.put_own_presence(session, &one.body))
                        .inspect_err(|error| {
                            let line = format!(
                                "the presence this node kept of {session} for its parked \
                                 hold isn't taken up: {error}"
                            );
                            self.say_paced(Paced::Refused, session, &line);
                        })
                        .ok()?;
                    Some(holding)
                });
            let Some(holding) = taken else {
                if found.is_some() || reading.whole {
                    let _ = fs::remove_file(&mark);
                }
                continue;
            };
            let id = self.open((0, None));
            if let Some(connection) = self.lock().connections.get_mut(&id) {
                connection.holding = Some(holding);
                connection.wake = Some(wake);
                connection.stands = true;
            }
            said!(
                "a worker's presence of {session}, kept while the hold it ran in is parked, \
                 stands again as this node starts"
            );
        }
    }
}

impl<S: Store> Present<'_, S> {
    /// The wake file of the hold this connection's process runs in, if
    /// it runs in one ([`super::own::wake_of`]), and none where the
    /// process now holding its number can't be told to be the one
    /// that connected: it started at another time, or the node read
    /// no start as it connected, when the process had gone already. A
    /// process that took the number since is no end of this
    /// connection, so the hold it runs in is none of the connection's
    /// to stand for, take over or end. Where the machine doesn't tell
    /// when a process began, as on a Mac, the number is all there is,
    /// and is taken at its word.
    pub(super) fn hold(&self) -> Option<String> {
        let shared = self.shared;
        let wake = super::own::wake_of(&shared.held, self.pid, &shared.processes)?;
        if !matches!(shared.processes.kernel(), Processes::Folder(_)) {
            return Some(wake);
        }
        let now = super::super::started_at(Some(self.pid), &shared.processes);
        (self.started.is_some() && now == self.started).then_some(wake)
    }

    /// Lets go what this connection holds, its leases before its
    /// presence, and closes it; the session it held, if any.
    pub(super) fn let_go(&self) -> Option<String> {
        if let Some(holding) = self.holdings.of(self.id) {
            self.unlease(&holding.session);
        }
        let wake = (self.holdings.lock().connections.get(&self.id))
            .and_then(|connection| connection.wake.clone());
        let holding = self.holdings.close(self.id)?;
        if let Err(error) = self.shared.store.remove_own_presence(&holding.session) {
            said!(
                "a worker's presence of {} couldn't be let go: {error}",
                holding.session
            );
        }
        if let Some(wake) = wake {
            unmark(&wake, &holding.session);
        }
        Some(holding.session)
    }

    /// Whether what this connection holds is kept though the hold
    /// `wake` wakes starts no program: that hold is parked, and the
    /// session's last word was that it parked, so it is there to be
    /// woken and every peer reads it so, where letting it go read as
    /// a session ended. Its leases go, since nothing of it runs; the
    /// presence stands as one whose connection closed, until the
    /// program its hold wakes takes it over or the hold ends. It is
    /// kept only once the node's own mark of it is written, which a
    /// node started after this one takes it up by, and is said once.
    fn keeps(&self, wake: Option<&str>) -> bool {
        let Some(wake) = wake.filter(|wake| parked(&self.shared.held).contains(*wake)) else {
            return false;
        };
        let Some(session) = self.holdings.of(self.id).map(|holding| holding.session) else {
            return false;
        };
        let parked = (self.shared.store.presences().iter()).any(|one| {
            one.elsewhere.is_none() && one.session == session && says_parked(&one.body, wake)
        });
        if !parked {
            return false;
        }
        let mark = kept_for(wake);
        if crate::hold::read_small(&mark).is_none_or(|said| said.trim() != session) {
            if let Err(error) = fs::write(&mark, &session) {
                said!("a worker's presence of {session} isn't kept for its parked hold: {error}");
                return false;
            }
            said!(
                "a worker's presence of {session} is kept past its connection's close: the \
                 hold it ran in is parked, and wakes it"
            );
        }
        self.unlease(&session);
        if let Some(connection) = self.holdings.lock().connections.get_mut(&self.id) {
            connection.stands = true;
        }
        true
    }

    /// What becomes of what this connection holds as it closes: it
    /// stands where the hold its process ran in, as its last presence
    /// was told, still lives, neither parked nor asked to end, and is
    /// let go otherwise. The hold is the
    /// one found while the process ran, since a process that has ended
    /// is in none. And it stands only where no other connection from
    /// that hold holds a session still: a program its hold's session
    /// started, present as a session of its own, is no program the
    /// hold starts again, so beside a living one it is let go.
    pub(super) fn leave(&self) {
        let held_in = {
            let held = self.holdings.lock();
            let wake = (held.connections.get(&self.id))
                .filter(|connection| connection.holding.is_some())
                .and_then(|connection| connection.wake.clone());
            let beside = held.connections.iter().any(|(id, other)| {
                *id != self.id && !other.stands && other.holding.is_some() && other.wake == wake
            });
            wake.filter(|_| !beside)
        };
        let stood = (held_in.clone())
            .filter(|wake| living(&self.shared.held).contains(wake))
            .and_then(|_| {
                let mut held = self.holdings.lock();
                let connection = held.connections.get_mut(&self.id)?;
                let session = connection.holding.as_ref()?.session.clone();
                connection.stands = true;
                Some(session)
            });
        let Some(session) = stood else {
            if !self.keeps(held_in.as_deref()) {
                self.let_go();
            }
            return;
        };
        let line = format!(
            "a worker's presence of {session} stands past its connection's close, while \
             the hold it ran in lives"
        );
        self.holdings.say_paced(Paced::Stood, &session, &line);
    }

    /// Settles what stands for the hold `wake` names, as this
    /// connection, whose process runs in it, presents `session`. One
    /// that stands as `session` is taken over as it stands, its leases
    /// with it, where this connection holds nothing yet, so the
    /// presence is judged as one said again and the leases read as
    /// they did until the session says its own. Any other has ended,
    /// since the hold's program is another session now, and is let go.
    /// What stands for another hold is left.
    pub(super) fn take_over(&self, wake: Option<&str>, session: &str) {
        if let Some(wake) = wake {
            self.holdings.take_up_kept(self.shared, Some(wake));
        }
        let ended = {
            let mut held = self.holdings.lock();
            let connections = &mut held.connections;
            if let Some(ours) = connections.get_mut(&self.id) {
                ours.wake = wake.map(str::to_owned);
            }
            let free = (connections.get(&self.id)).is_some_and(|ours| ours.holding.is_none());
            let stood: Vec<(u64, i32, bool)> = (connections.iter())
                .filter(|(_, other)| {
                    other.stands && wake.is_some() && other.wake.as_deref() == wake
                })
                .map(|(id, other)| {
                    let same = (other.holding.as_ref()).is_some_and(|its| its.session == session);
                    (*id, other.pid, same && free)
                })
                .collect();
            let mut ended = Vec::new();
            for (id, pid, taken) in stood {
                if !taken {
                    ended.push((id, pid));
                } else if let Some(was) = connections.remove(&id)
                    && let Some(ours) = connections.get_mut(&self.id)
                {
                    ours.holding = was.holding;
                    ours.leased = was.leased;
                    // Woken, it is no presence kept for a parked hold.
                    if let Some(wake) = wake {
                        unmark(wake, session);
                    }
                }
            }
            ended
        };
        for (id, pid) in ended {
            let stood = Present {
                shared: self.shared,
                holdings: self.holdings,
                id,
                pid,
                started: None,
            };
            if let Some(was) = stood.let_go() {
                let line = format!(
                    "a worker's presence of {was}, which stood since its connection closed, \
                     is let go: {session} presents in the hold it ran in"
                );
                let last = format!("{was} as {session} presented");
                self.holdings.say_paced(Paced::Presented, &last, &line);
            }
        }
    }
}
