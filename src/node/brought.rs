//! What a node brings back as it starts: each session held here whose
//! holder died and that didn't end of itself, started again as pi's bare
//! resume of it, in the folder its record names. A holder that ends takes
//! its record with it, so a record whose holder no longer runs is one a
//! kill, a crash or the node's own service stopping left behind.
//!
//! Each is judged against the book of sessions first. One the book can't
//! name, one standing on any machine of the realm, one parked, and one
//! whose presence was written since the node started, which came back on
//! its own, are each left, said once on the node's log. The rest go the
//! most recently active first, as any resume does, so the machine's live
//! ceiling and the book of starts' hour decide how many come back; each
//! refused is said on the log with why. A record brought back is taken
//! away once its new hold has started, so a second start of the node
//! brings nothing back twice.

use std::sync::Arc;
use std::time::Duration;

use crate::declared::Kind;
use crate::hold::{self, Held};
use crate::placement::{Need, Work};
use crate::record::{Session, State};
use crate::store::Store;
use crate::wire::{By, Start};

use super::{Shared, Vouched, Whither, standing, starts};

/// How long a node waits after it starts before bringing back what it
/// held: long enough for its links to carry what stands on the machines
/// they reach, so a session taken up elsewhere while it was down isn't
/// started twice, and for a holder that comes back on its own to say so.
pub const SETTLES: Duration = Duration::from_secs(30);

/// A session a dead holder left, to bring back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bringing {
    /// The record its holder left.
    pub record: Held,
    /// The session it held.
    pub session: String,
    /// When its presence was last written, in milliseconds since the
    /// epoch: the most recently active come back first.
    pub at: i64,
}

/// A record left where it lies, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// The record's id.
    pub held: String,
    /// Why it isn't brought back.
    pub why: String,
}

/// Which of `records`, each left by a holder that no longer runs on
/// `machine`, come back, judged by `sessions`, the book of sessions across
/// the realm, for a node that `began` at that many milliseconds since the
/// epoch: those to bring back, the most recently active first, and those
/// left, each with why.
#[must_use]
pub fn judged(
    records: Vec<Held>,
    sessions: &[Session],
    machine: &str,
    began: i64,
) -> (Vec<Bringing>, Vec<Left>) {
    let mut bringing = Vec::new();
    let mut left = Vec::new();
    for record in records {
        match judge(&record, sessions, machine, began) {
            Ok((session, at)) => bringing.push(Bringing {
                record,
                session,
                at,
            }),
            Err(why) => left.push(Left {
                held: record.id,
                why,
            }),
        }
    }
    bringing.sort_by_key(|one| std::cmp::Reverse(one.at));
    (bringing, left)
}

/// The session `record` held and when its presence was last written,
/// where it comes back, or why it is left.
fn judge(
    record: &Held,
    sessions: &[Session],
    machine: &str,
    began: i64,
) -> Result<(String, i64), String> {
    if record.parked {
        return Err("it was parked, so it stays parked".to_owned());
    }
    let session = held_session(record, sessions, machine).ok_or_else(|| {
        "the book of sessions can't say which session it held, so nothing can resume it".to_owned()
    })?;
    if let Some(standing) = sessions
        .iter()
        .find(|one| one.id == session && one.state != State::Ended)
    {
        return Err(format!("{session} stands on {} already", standing.machine));
    }
    let here = sessions
        .iter()
        .find(|one| one.id == session && one.machine == machine)
        .ok_or_else(|| format!("the book of sessions doesn't know {session}"))?;
    let at = standing::changed(here)
        .ok_or_else(|| format!("when {session}'s presence was last written can't be read"))?;
    if at >= began {
        return Err(format!(
            "{session}'s presence was written since the node started, so it came back on its own"
        ));
    }
    Ok((session.to_owned(), at))
}

/// The session `record` held on `machine`: the one its command resumes,
/// as pi's bare resume names it, or else the one whose presence names
/// the record's program as its owner.
fn held_session<'a>(record: &'a Held, sessions: &'a [Session], machine: &str) -> Option<&'a str> {
    if let Some(named) = starts::reopens(&record.command) {
        return Some(named);
    }
    let owned = |one: &&Session| {
        record.pid != 0
            && one.machine == machine
            && one
                .presence
                .get("owner")
                .and_then(|owner| owner.get("pid"))
                .and_then(serde_json::Value::as_u64)
                == Some(u64::from(record.pid))
    };
    sessions.iter().find(owned).map(|one| one.id.as_str())
}

/// Who a session brought back is started as: an agent in the strictest
/// fence it was seen in here, strict where that can't be read, and the
/// person where it was only ever seen unfenced, as it ran.
fn starts_as(seen: Option<Kind>) -> By {
    match seen {
        Some(Kind::None) => By::Person,
        Some(kind) => By::Agent(kind),
        None => By::Agent(Kind::Strict),
    }
}

impl<S: Store> Shared<S> {
    /// Brings back what this node's machine held when its holders died,
    /// as the module says, for a node that `began` at that many
    /// milliseconds since the epoch, after [`SETTLES`].
    pub(super) async fn bring_back_after_settling(self, began: i64) {
        tokio::time::sleep(SETTLES).await;
        self.bring_back_held(began).await;
    }

    /// Puts back the records a reboot took from this machine's folder of
    /// held sessions, from the copy this node keeps, so they come back as
    /// any a dead holder left.
    pub(super) fn restore_held(&self) {
        let Some(kept) = &self.keeps_held else {
            return;
        };
        match hold::kept::restore(&self.held, kept) {
            Ok(0) => {}
            Ok(put) => eprintln!("{put} held put back from {}", kept.display()),
            Err(error) => eprintln!("held isn't put back from {}: {error}", kept.display()),
        }
    }

    /// Keeps a copy of the records of what this machine holds, as they
    /// stand now, where a reboot leaves it.
    pub(super) fn keep_held(&self) {
        let Some(kept) = &self.keeps_held else {
            return;
        };
        if let Err(error) = hold::kept::keep(&self.held, kept) {
            eprintln!("held isn't kept in {}: {error}", kept.display());
        }
    }

    /// Brings back what this node's machine held when its holders died,
    /// judged now, unless the node was told to bring back nothing.
    pub(super) async fn bring_back_held(&self, began: i64) {
        if self.keeps_held.is_none() {
            return;
        }
        self.read_sessions();
        let sessions = self.lock().state.sessions();
        let (bringing, left) = judged(
            hold::kept::left(&self.held),
            &sessions,
            &self.machine,
            began,
        );
        for one in left {
            eprintln!("held {} isn't brought back: {}", one.held, one.why);
        }
        for one in bringing {
            let charged = self
                .starts
                .starters()
                .of(&self.machine, &one.record.id)
                .and_then(|cell| sessions.iter().find(|session| session.address == cell))
                .map(|session| session.id.clone());
            self.bring_back(&one, charged).await;
        }
    }

    /// Starts `one` again, as pi's bare resume of its session in its
    /// record's folder, counted toward `charged`'s cell, and takes its
    /// record away once it has started.
    async fn bring_back(&self, one: &Bringing, charged: Option<String>) {
        let asked = self.brought_back_declaring(Start {
            work: Work {
                needs: vec![Need::Machine(self.machine.clone())],
                prefers: Vec::new(),
                tolerates: Vec::new(),
                may_wait: false,
                lasts: None,
                fence: None,
            },
            folder: Some(one.record.folder.clone()),
            command: ["pi", "--session", &one.session]
                .map(str::to_owned)
                .to_vec(),
            may_cost: false,
            carries: false,
            once: None,
            strict: false,
        });
        let by = starts_as(self.fences.strictest(&one.session).ok());
        let mut asking = self.clone();
        asking.vouched = Some(Arc::new(Vouched {
            by,
            charged: charged.clone(),
            unfenced: None,
        }));
        let (session, held) = (&one.session, &one.record.id);
        match asking
            .counted((by, charged), asked, 0, Whither::Placed, None)
            .await
        {
            Ok(_) => {
                eprintln!("held {held} is brought back as {session}");
                if let Err(error) = hold::kept::forget(&self.held, held) {
                    eprintln!("held {held}'s record wasn't taken away: {error}");
                }
            }
            Err(why) => eprintln!("held {held} isn't brought back as {session}: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, command: &[&str], pid: u32, parked: bool) -> Held {
        Held {
            id: id.to_owned(),
            command: command.iter().map(|&word| word.to_owned()).collect(),
            folder: "/nowhere/quest".into(),
            holder: u32::MAX,
            pid,
            parked,
            since: "2026-11-27T09:00:00Z".to_owned(),
            windows: Vec::new(),
        }
    }

    fn session(id: &str, machine: &str, state: State, at: &str, pid: u32) -> Session {
        let presence = serde_json::json!({
            "session": id,
            "addresses": ["SAK9FZ"],
            "at": at,
            "owner": {"pid": pid},
        });
        let mut one = crate::mesh::session(
            &crate::store::Presence {
                session: id.to_owned(),
                body: Arc::new(presence),
                elsewhere: None,
                lives: state != State::Ended,
                unreachable_since: None,
            },
            machine,
        )
        .expect("a session");
        one.state = state;
        one
    }

    /// 09:30 on 27 November 2026, when the node in these tests began.
    fn began() -> i64 {
        "2026-11-27T09:30:00Z"
            .parse::<jiff::Timestamp>()
            .expect("an instant")
            .as_millisecond()
    }

    #[test]
    fn a_dead_holders_unended_session_is_brought_back_the_most_recent_first() {
        let records = vec![
            record("tern1", &["pi", "--session", "s-tern"], 41, false),
            record("wren1", &["pi"], 42, false),
        ];
        let sessions = [
            session("s-tern", "skiff", State::Ended, "2026-11-27T09:00:00Z", 41),
            session("s-wren", "skiff", State::Ended, "2026-11-27T09:10:00Z", 42),
        ];
        let (bringing, left) = judged(records, &sessions, "skiff", began());
        let named: Vec<_> = bringing.iter().map(|one| one.session.as_str()).collect();
        assert_eq!(
            named,
            ["s-wren", "s-tern"],
            "a bare pi is known by its presence, and the newest goes first"
        );
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_session_standing_parked_unknown_or_back_on_its_own_is_left() {
        let records = vec![
            record("osprey1", &["pi", "--session", "s-osprey"], 0, true),
            record("kestrel1", &["pi", "--session", "s-kestrel"], 43, false),
            record("harbour1", &["pi", "--session", "s-harbour"], 44, false),
            record("wren1", &["pi", "--session", "s-wren"], 45, false),
            record("tern1", &["pi"], 46, false),
        ];
        let sessions = [
            session("s-kestrel", "tern", State::Idle, "2026-11-27T09:00:00Z", 7),
            session("s-wren", "skiff", State::Ended, "2026-11-27T09:31:00Z", 45),
        ];
        let (bringing, left) = judged(records, &sessions, "skiff", began());
        assert!(bringing.is_empty(), "{bringing:?}");
        let why = |held: &str| {
            left.iter()
                .find(|one| one.held == held)
                .map(|one| one.why.clone())
                .unwrap_or_default()
        };
        assert!(why("osprey1").contains("stays parked"), "{left:?}");
        assert!(why("kestrel1").contains("stands on tern"), "{left:?}");
        assert!(
            why("harbour1").contains("doesn't know s-harbour"),
            "{left:?}"
        );
        assert!(why("wren1").contains("came back on its own"), "{left:?}");
        assert!(why("tern1").contains("can't say which session"), "{left:?}");
    }

    #[test]
    fn a_session_comes_back_no_looser_than_it_was_seen() {
        assert_eq!(starts_as(Some(Kind::Strict)), By::Agent(Kind::Strict));
        assert_eq!(starts_as(Some(Kind::Fence)), By::Agent(Kind::Fence));
        assert_eq!(
            starts_as(None),
            By::Agent(Kind::Strict),
            "strict where what was seen can't be read"
        );
        assert_eq!(
            starts_as(Some(Kind::None)),
            By::Person,
            "the person's own, never fenced, as it ran"
        );
    }
}
