//! What one node holds in memory for its clients: the sessions it knows of
//! and the latest messages, each change returned as the event a watch
//! sends.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ops::Bound;
use std::sync::Arc;

use crate::group::{Group, Pattern};
use crate::record::{Message, Session};
use crate::unanswered::{Open, Unanswered};
use crate::wire::Event;

/// How many messages the node keeps in memory, the first heard let go
/// first. The mesh keeps a week of them, a few thousand, so this holds
/// all of them with room to spare.
pub const KEPT_MESSAGES: usize = 50_000;

/// Why a watch can't pick up after a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// The message isn't held, as once it is older than every one kept.
    Unheld,
    /// More than this many came after it.
    MoreThan(usize),
}

/// Every message heard after one a watch picks up after.
#[derive(Debug, PartialEq, Eq)]
pub struct Since {
    /// In the order heard.
    pub messages: Vec<Message>,
    /// Whether the node read the one picked up after from its store when
    /// it started, rather than hearing it since, so the order heard
    /// before the start, which isn't kept, may have put others after it.
    pub stored: bool,
}

/// The sessions and messages one node holds.
#[derive(Debug, Default)]
pub struct State {
    sessions: BTreeMap<String, Session>,
    /// Each shared, so a reader takes them all while the node is locked
    /// by counting each once more, and reads them once it is let go.
    messages: VecDeque<Arc<Message>>,
    /// Each message held, by its id, with its place among the others in
    /// the order heard: messages are kept in the order sent, but a watch
    /// picks up in the order heard, so one caught up late is never behind
    /// it. What the node's first read of its store held sits below
    /// nought, before everything heard since, however the read and a
    /// live message crossed.
    message_ids: HashMap<String, i64>,
    /// Each message held, by its place in the order heard, so a watch
    /// reads only what came after the one it picks up after.
    by_heard: BTreeMap<i64, Arc<Message>>,
    /// The next message heard's place.
    heard: i64,
    /// Whether the node's read of its store at start has ended, so a
    /// later read is heard as it comes.
    read_store: bool,
    /// The ids of the latest [`KEPT_MESSAGES`] messages let go, oldest
    /// first, and the same as a set. Let go in the order heard, one may
    /// still be among the newest the store holds, which a rescan would
    /// otherwise read again and send to every watch as new.
    let_go: VecDeque<Arc<str>>,
    let_go_ids: HashSet<Arc<str>>,
    /// What waits among the messages, kept as each comes.
    unanswered: Unanswered,
}

impl State {
    /// Every session, by id.
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions.values().cloned().collect()
    }

    /// Every session, by id, as held.
    pub fn each_session(&self) -> impl Iterator<Item = &Session> {
        self.sessions.values()
    }

    /// Every message held, in the order they were sent.
    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.messages.iter().map(AsRef::as_ref)
    }

    /// Every message held, in the order they were sent, shared, to read
    /// once the node is let go: 50,000 take well under a millisecond, as
    /// `tests/ties.rs` measures.
    #[must_use]
    pub fn shared_messages(&self) -> Vec<Arc<Message>> {
        self.messages.iter().cloned().collect()
    }

    /// What each session says it works on, by its address, for those that
    /// say: a session on `machine` before one of the same address
    /// elsewhere, as a cell there is the one murmuring there.
    pub fn purposes(&self, machine: &str) -> HashMap<String, String> {
        let mut purposes = HashMap::new();
        let (here, elsewhere): (Vec<&Session>, Vec<&Session>) = self
            .sessions
            .values()
            .partition(|session| session.machine == machine);
        for session in elsewhere.into_iter().chain(here) {
            if let Some(working_on) = &session.working_on {
                purposes.insert(session.address.clone(), working_on.clone());
            }
        }
        purposes
    }

    /// Takes `sessions` as every session there is, returning an event for
    /// each that changed, came or went.
    pub fn set_sessions(&mut self, sessions: Vec<Session>) -> Vec<Event> {
        let mut events = Vec::new();
        let gone: Vec<String> = self
            .sessions
            .keys()
            .filter(|id| !sessions.iter().any(|session| &session.id == *id))
            .cloned()
            .collect();
        for id in gone {
            self.sessions.remove(&id);
            events.push(Event::SessionForgotten { id });
        }
        for session in sessions {
            if self.sessions.get(&session.id) != Some(&session) {
                self.sessions.insert(session.id.clone(), session.clone());
                events.push(Event::SessionChanged {
                    session: Box::new(session),
                });
            }
        }
        events
    }

    /// Keeps `message` unless it is already held, returning it if it is new,
    /// its time said in [one form](in_one_form). Messages are kept in the
    /// order they were sent, however late one arrives, as one caught up
    /// over a link does.
    pub fn add_message(&mut self, message: Message) -> Option<Message> {
        if self.knows_message(&message.id) {
            return None;
        }
        let place = self.heard;
        self.heard += 1;
        Some(self.keep(in_one_form(message, jiff::Timestamp::now()), place))
    }

    /// Keeps `message`, new and in one form, at `place` in the order
    /// heard, returning it.
    fn keep(&mut self, message: Message, place: i64) -> Message {
        let shared = Arc::new(message.clone());
        self.message_ids.insert(message.id.clone(), place);
        self.by_heard.insert(place, Arc::clone(&shared));
        let at = self
            .messages
            .partition_point(|held| sent_first(held, &message));
        self.messages.insert(at, shared);
        self.unanswered
            .add(&message, jiff::Timestamp::now().as_millisecond());
        // Let go in the order heard, as a watch picks up after a message
        // in that order: one caught up late after a reader's mark then
        // goes only once the mark has, and a pick-up after the mark is
        // refused rather than missing it.
        while self.messages.len() > KEPT_MESSAGES {
            let Some((_, gone)) = self.by_heard.pop_first() else {
                break;
            };
            self.message_ids.remove(&gone.id);
            self.letting_go(&gone.id);
            let at = self
                .messages
                .partition_point(|held| sent_first(held, &gone));
            if self.messages.get(at).is_some_and(|held| held.id == gone.id) {
                self.messages.remove(at);
            }
        }
        message
    }

    /// Remembers that the message `id` was let go, forgetting the oldest
    /// let go past [`KEPT_MESSAGES`] of them.
    fn letting_go(&mut self, id: &str) {
        let id: Arc<str> = Arc::from(id);
        if !self.let_go_ids.insert(Arc::clone(&id)) {
            return;
        }
        self.let_go.push_back(id);
        while self.let_go.len() > KEPT_MESSAGES {
            if let Some(old) = self.let_go.pop_front() {
                self.let_go_ids.remove(&old);
            }
        }
    }

    /// The questions waiting and holds standing among the messages held,
    /// as `now` stands, oldest first, a peer going by every address
    /// `aliases` gives it.
    pub fn unanswered(&self, aliases: impl Fn(&str) -> Vec<String>, now: i64) -> Vec<Open> {
        self.unanswered.open(aliases, now)
    }

    /// Whether the message `id` is held.
    #[must_use]
    pub fn holds_message(&self, id: &str) -> bool {
        self.message_ids.contains_key(id)
    }

    /// Whether the message `id` is held, or was let go lately, so is
    /// never kept again: a watch has had it already.
    #[must_use]
    pub fn knows_message(&self, id: &str) -> bool {
        self.message_ids.contains_key(id) || self.let_go_ids.contains(id)
    }

    /// Says the node's read of its store at start has ended, however it
    /// ended, so a read after it is heard as it comes, never before what
    /// was heard live: a start's read that failed before keeping any
    /// would otherwise leave the next read to be placed first.
    pub fn store_read(&mut self) {
        self.read_store = true;
    }

    /// Keeps many messages at once, as when a node reads its store,
    /// returning those that are new, in the order sent. The first read is
    /// heard before every message heard live, since the store held it
    /// before the node started; a later one, as a rescan, is heard as it
    /// is read.
    pub fn add_messages(&mut self, messages: Vec<Message>) -> Vec<Message> {
        let heard = jiff::Timestamp::now();
        let mut seen = HashSet::new();
        let mut messages: Vec<Message> = messages
            .into_iter()
            .filter(|message| !self.knows_message(&message.id) && seen.insert(message.id.clone()))
            .map(|message| in_one_form(message, heard))
            .collect();
        messages.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        let first = !self.read_store;
        self.read_store = true;
        // Below nought, ending just before the first message heard live.
        let mut place = if first {
            -i64::try_from(messages.len()).unwrap_or(i64::MAX)
        } else {
            self.heard
        };
        let mut kept = Vec::with_capacity(messages.len());
        for message in messages {
            kept.push(self.keep(message, place));
            place += 1;
        }
        if !first {
            self.heard = place;
        }
        kept
    }

    /// The latest `limit` messages to the groups `groups` hears, oldest
    /// first.
    pub fn recent(&self, groups: &Pattern, limit: usize) -> Vec<Message> {
        let mut found: Vec<Message> = self
            .messages
            .iter()
            .rev()
            .filter(|message| message.groups.iter().any(|group| groups.matches(group)))
            .take(limit)
            .map(|message| Message::clone(message))
            .collect();
        found.reverse();
        found
    }

    /// Every message to the groups `groups` hears that was heard after the
    /// message `id`, in the order heard. Heard, not sent: one caught up
    /// late over a link, or sent by a machine whose clock runs behind,
    /// sorts before messages a reader has already read, yet is still to
    /// come. A message to a group not heard still marks where to pick up.
    /// A node that restarts hears its store again in the order sent, and
    /// says so of one picked up after from there.
    ///
    /// # Errors
    ///
    /// When `id` isn't held, as once it is older than every message kept,
    /// or more than `at_most` came after it.
    pub fn since(&self, groups: &Pattern, id: &str, at_most: usize) -> Result<Since, Missed> {
        let mark = *self.message_ids.get(id).ok_or(Missed::Unheld)?;
        let messages: Vec<Message> = self
            .by_heard
            .range((Bound::Excluded(mark), Bound::Unbounded))
            .map(|(_, message)| message)
            .filter(|message| message.groups.iter().any(|group| groups.matches(group)))
            .take(at_most.saturating_add(1))
            .map(|message| Message::clone(message))
            .collect();
        if messages.len() > at_most {
            return Err(Missed::MoreThan(at_most));
        }
        Ok(Since {
            messages,
            stored: mark < 0,
        })
    }

    /// The latest `each` messages of every group, oldest first: what each
    /// conversation was saying lately, however quiet the others are. A
    /// message to several groups is among them while it is among the
    /// latest of any.
    #[must_use]
    pub fn latest_by_group(&self, each: usize) -> Vec<Message> {
        let mut counted: HashMap<&Group, usize> = HashMap::new();
        let mut found: Vec<Message> = self
            .messages
            .iter()
            .rev()
            .filter(|message| {
                let mut latest = false;
                for group in &message.groups {
                    let count = counted.entry(group).or_default();
                    latest |= *count < each;
                    *count += 1;
                }
                latest
            })
            .map(|message| Message::clone(message))
            .collect();
        found.reverse();
        found
    }
}

/// `message` with its time said in UTC to the millisecond, as
/// `2026-11-16T17:00:00.000Z`, so the order of the times held is the
/// order of their words: one written with an offset, or more finely,
/// would otherwise sort apart from when it was sent. A time that is no
/// time is when it was `heard`, which it then stays.
fn in_one_form(mut message: Message, heard: jiff::Timestamp) -> Message {
    let sent = message.at.parse::<jiff::Timestamp>().unwrap_or(heard);
    message.at = format!("{sent:.3}");
    message
}

/// Whether `held` was sent before `message`, by time and then by id.
fn sent_first(held: &Message, message: &Message) -> bool {
    (&held.at, &held.id) < (&message.at, &message.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::Group;
    use crate::record::State as Standing;

    /// Times a second apart, the first at index one.
    const AT: [&str; 5] = [
        "2026-10-26T20:00:00Z",
        "2026-10-26T20:00:01Z",
        "2026-10-26T20:00:02Z",
        "2026-10-26T20:00:03Z",
        "2026-10-26T20:00:04Z",
    ];

    fn message(id: &str, at: &str, group: &str) -> Message {
        Message {
            id: id.to_owned(),
            at: at.to_owned(),
            from: "4UHC5Q".to_owned(),
            groups: vec![Group::new(group).expect("the test names a valid group")],
            intent: None,
            text: format!("message {id}"),
            re: None,
            supersedes: None,
            from_realm: None,
            for_realm: None,
            ends_hold: false,
            pid: None,
            hosted: false,
            invite: None,
            rest: serde_json::Map::new(),
        }
    }

    fn session(id: &str, state: Standing) -> Session {
        Session {
            id: id.to_owned(),
            address: id.to_uppercase(),
            machine: "skiff".to_owned(),
            title: None,
            working_on: None,
            groups: Vec::new(),
            state,
            step: None,
            since: None,
            orchestrated_by: None,
            quest: None,
            wants: None,
            landings: Vec::new(),
            doing: None,
            events: Vec::new(),
            window: None,
            held: None,
            started_by: None,
            owner: None,
            starter_quest: None,
            attach: None,
            host: None,
            conversation: None,
            at: "2026-10-26T20:00:00Z".to_owned(),
            presence: serde_json::Value::Null.into(),
        }
    }

    #[test]
    fn a_purpose_is_what_a_session_says_it_works_on_here_first() {
        let mut state = State::default();
        let working = |id: &str, machine: &str, on: Option<&str>| Session {
            address: "KP0L6A".to_owned(),
            machine: machine.to_owned(),
            working_on: on.map(str::to_owned),
            ..session(id, Standing::Idle)
        };
        state.set_sessions(vec![
            working("a", "skiff", Some("the murmur kind")),
            working("b", "kestrel", Some("the tide")),
            working("c", "skiff", None),
        ]);
        assert_eq!(
            state.purposes("skiff"),
            HashMap::from([("KP0L6A".to_owned(), "the murmur kind".to_owned())]),
            "the session here says it, and one saying nothing says no other"
        );
    }

    #[test]
    fn a_message_is_kept_once() {
        let mut state = State::default();
        assert!(
            state.add_message(message("a", AT[1], "quest.x")).is_some(),
            "a new message is kept"
        );
        assert!(
            state.add_message(message("a", AT[1], "quest.x")).is_none(),
            "a repeat is dropped"
        );
        assert_eq!(state.recent(&Pattern::everything(), 10).len(), 1);
    }

    #[test]
    fn messages_since_one_are_the_later_ones_the_groups_hear() {
        let mut state = State::default();
        state.add_messages(vec![
            message("a", AT[1], "quest.x"),
            message("b", AT[2], "quest.x"),
            message("c", AT[3], "peer.y"),
            message("d", AT[4], "quest.x"),
        ]);
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        let since = |id: &str| ids(state.since(&quests, id, 10));
        assert_eq!(
            since("a"),
            Ok(vec!["b".to_owned(), "d".to_owned()]),
            "the later messages to the groups heard, oldest first"
        );
        assert_eq!(
            since("c"),
            Ok(vec!["d".to_owned()]),
            "a message to a group not heard still marks where to pick up"
        );
        assert_eq!(since("d"), Ok(Vec::new()), "nothing is after the latest");
        assert_eq!(
            since("z"),
            Err(Missed::Unheld),
            "a message not held marks nowhere"
        );
    }

    // Round 3 of #699: messages were let go in the order sent but picked
    // up after in the order heard, so one caught up late after the mark
    // went first while the mark stayed, and a pick-up said it missed none.
    #[test]
    fn a_message_heard_after_a_mark_is_never_let_go_before_it() {
        let mut state = State::default();
        state.add_message(message("mark", AT[2], "quest.x"));
        state.add_message(message("late", AT[1], "quest.x"));
        let base: jiff::Timestamp = AT[3].parse().expect("a time");
        for at in 0..KEPT_MESSAGES - 1 {
            let after = jiff::SignedDuration::from_millis(i64::try_from(at).expect("few"));
            let sent = base.checked_add(after).expect("a time");
            state.add_message(message(&format!("m{at}"), &format!("{sent:.3}"), "peer.y"));
        }
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        let since = ids(state.since(&quests, "mark", 10));
        assert!(
            matches!(since, Err(Missed::Unheld))
                || since
                    .as_ref()
                    .is_ok_and(|ids| ids.contains(&"late".to_owned())),
            "a pick-up after the mark misses none heard after it: {since:?}"
        );
        assert_eq!(
            (state.by_heard.len(), state.message_ids.len()),
            (KEPT_MESSAGES, KEPT_MESSAGES),
            "what is held in each order is the same"
        );
    }

    // Round 4 of #699: letting go in the order heard let go of a message
    // among the store's newest, which a rescan read again and sent to
    // every watch as new.
    #[test]
    fn a_message_let_go_is_never_kept_again() {
        let mut state = State::default();
        let base: jiff::Timestamp = AT[3].parse().expect("a time");
        let sent = |at: usize| {
            let after = jiff::SignedDuration::from_millis(i64::try_from(at).expect("few"));
            format!("{:.3}", base.checked_add(after).expect("a time"))
        };
        let each: Vec<Message> = (0..KEPT_MESSAGES)
            .map(|at| message(&format!("m{at}"), &sent(at), "peer.y"))
            .collect();
        for one in each.clone() {
            state.add_message(one);
        }
        // Caught up late over a link, sent before every one held.
        state.add_message(message("late", AT[1], "peer.y"));
        assert!(!state.holds_message("m0"), "the first heard is let go");
        assert_eq!(
            state.add_messages(each).len(),
            0,
            "a rescan keeps none let go, so sends none to a watch again"
        );
        assert!(
            state
                .add_message(message("m0", &sent(0), "peer.y"))
                .is_none(),
            "nor does a link saying it again"
        );
    }

    // Round 4 of #699: a start whose read of the store failed left the
    // next read to be heard below nought, before the messages heard live,
    // so a reader picking up after one of them missed what it read.
    #[test]
    fn a_read_once_the_starts_read_ended_is_heard_as_it_comes() {
        let mut state = State::default();
        state.add_message(message("live", AT[2], "quest.x"));
        state.store_read();
        state.add_messages(vec![message("read", AT[1], "quest.x")]);
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        assert_eq!(
            ids(state.since(&quests, "live", 10)),
            Ok(vec!["read".to_owned()]),
            "a read after the start's is heard after what came live"
        );
    }

    /// The ids of the messages `found` holds, in its order.
    fn ids(found: Result<Since, Missed>) -> Result<Vec<String>, Missed> {
        found.map(|found| {
            found
                .messages
                .into_iter()
                .map(|message| message.id)
                .collect()
        })
    }

    #[test]
    fn messages_since_one_are_those_heard_after_it_in_the_order_heard() {
        let mut state = State::default();
        state.add_message(message("a", AT[2], "quest.x"));
        state.add_message(message("b", AT[3], "quest.x"));
        // Caught up over a link once B was read, though sent before both.
        state.add_message(message("c", AT[1], "quest.x"));
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        assert_eq!(
            ids(state.since(&quests, "b", 10)),
            Ok(vec!["c".to_owned()]),
            "a message heard after the one named comes, whenever it was sent"
        );
        assert_eq!(
            ids(state.since(&quests, "a", 10)),
            Ok(vec!["b".to_owned(), "c".to_owned()]),
            "in the order heard, so the last one read marks where to pick up"
        );
    }

    // Round 2 of #699: a node that took a message in while it first read
    // its store heard it before every stored one, so a reader picking up
    // after the last one it read before the node started skipped it.
    #[test]
    fn a_nodes_first_read_of_its_store_is_heard_before_what_came_while_it_read() {
        let mut state = State::default();
        // Written while the read was under way, though sent after both.
        state.add_message(message("c", AT[3], "quest.x"));
        state.add_messages(vec![
            message("a", AT[1], "quest.x"),
            message("b", AT[2], "quest.x"),
        ]);
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        assert_eq!(
            ids(state.since(&quests, "b", 10)),
            Ok(vec!["c".to_owned()]),
            "what the store held came before the node started"
        );
        assert!(
            state
                .since(&quests, "b", 10)
                .is_ok_and(|since| since.stored),
            "and one picked up after from there is said to be"
        );
        assert!(
            state
                .since(&quests, "c", 10)
                .is_ok_and(|since| !since.stored),
            "where one heard since the start isn't"
        );
    }

    // Round 2 of #699: a rescan's messages went to no watch, yet were
    // heard before the next live one, so a watch picking up after that
    // one never saw them.
    #[test]
    fn a_later_read_of_the_store_is_heard_as_it_is_read_and_returns_what_is_new() {
        let mut state = State::default();
        state.add_messages(vec![message("a", AT[2], "quest.x")]);
        state.add_message(message("b", AT[3], "quest.x"));
        let new = state.add_messages(vec![
            message("a", AT[2], "quest.x"),
            message("c", AT[1], "quest.x"),
        ]);
        assert_eq!(
            new.into_iter()
                .map(|message| message.id)
                .collect::<Vec<_>>(),
            ["c"],
            "a rescan returns only what it took in, for the node to send its watches"
        );
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        assert_eq!(
            ids(state.since(&quests, "b", 10)),
            Ok(vec!["c".to_owned()]),
            "and it is heard after what came before it, whenever it was sent"
        );
    }

    #[test]
    fn more_messages_since_one_than_are_asked_for_mark_nowhere() {
        let mut state = State::default();
        state.add_messages(vec![
            message("a", AT[1], "quest.x"),
            message("b", AT[2], "quest.x"),
            message("c", AT[3], "peer.y"),
            message("d", AT[4], "quest.x"),
        ]);
        let quests = Pattern::new("quest.*").expect("a valid pattern");
        assert!(
            state.since(&quests, "a", 2).is_ok(),
            "as many as asked for come, counting only the groups heard"
        );
        assert_eq!(
            state.since(&quests, "a", 1),
            Err(Missed::MoreThan(1)),
            "more than asked for can't all come, so it can't be picked up after"
        );
    }

    #[test]
    fn each_groups_latest_are_kept_however_quiet_the_others() {
        let mut state = State::default();
        state.add_messages(vec![
            message("a1", AT[1], "quest.a"),
            message("b1", AT[2], "quest.b"),
            message("b2", AT[3], "quest.b"),
            message("b3", AT[4], "quest.b"),
        ]);
        let ids: Vec<String> = state
            .latest_by_group(2)
            .into_iter()
            .map(|message| message.id)
            .collect();
        assert_eq!(
            ids,
            ["a1", "b2", "b3"],
            "a quiet group's last message stays beside a busy one's latest two, oldest first"
        );
    }

    #[test]
    fn recent_messages_come_oldest_first_from_the_groups_asked_for() {
        let mut state = State::default();
        state.add_messages(vec![
            message("c", AT[3], "quest.x"),
            message("a", AT[1], "quest.x"),
            message("b", AT[2], "peer.y"),
            message("d", AT[4], "quest.x"),
        ]);
        let quests = Pattern::new("quest.*").expect("the test names a valid pattern");
        let ids: Vec<String> = state.recent(&quests, 2).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["c", "d"]);
    }

    #[test]
    fn a_message_arriving_late_takes_its_place_by_when_it_was_sent() {
        let mut state = State::default();
        state.add_message(message("b", "2026-10-26T20:00:02Z", "quest.x"));
        state.add_message(message("c", "2026-10-26T20:00:03Z", "quest.x"));
        state.add_message(message("a", "2026-10-26T20:00:01Z", "quest.x"));
        let ids: Vec<String> = state
            .recent(&Pattern::everything(), 2)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["b", "c"], "the latest two, not the last to arrive");
    }

    #[test]
    fn each_time_is_held_in_one_form_so_its_words_sort_as_it_was_sent() {
        let mut state = State::default();
        state.add_messages(vec![
            message("a", "2026-10-26T20:00:00.5Z", "quest.x"),
            message("b", "2026-10-26T15:00:01-05:00", "quest.x"),
        ]);
        let heard = state
            .add_message(message("c", "no time", "quest.x"))
            .expect("a new message");
        let held: Vec<(&str, &str)> = state
            .messages()
            .map(|message| (message.id.as_str(), message.at.as_str()))
            .collect();
        assert_eq!(
            held[..2],
            [
                ("a", "2026-10-26T20:00:00.500Z"),
                ("b", "2026-10-26T20:00:01.000Z")
            ],
            "in UTC to the millisecond, in the order they were sent"
        );
        let at: jiff::Timestamp = heard.at.parse().expect("no time is when it was heard");
        let ago = jiff::Timestamp::now().as_millisecond() - at.as_millisecond();
        assert!((0..60_000).contains(&ago), "heard {ago} ms ago");
        assert_eq!(held[2], ("c", heard.at.as_str()), "held as it was told");
    }

    #[test]
    fn only_what_changed_among_sessions_is_sent() {
        let mut state = State::default();
        assert_eq!(
            state.set_sessions(vec![session("a", Standing::Idle)]).len(),
            1
        );
        assert!(
            state
                .set_sessions(vec![session("a", Standing::Idle)])
                .is_empty(),
            "nothing changed"
        );
        assert_eq!(
            state.set_sessions(vec![session("b", Standing::Busy)]),
            [
                Event::SessionForgotten { id: "a".to_owned() },
                Event::SessionChanged {
                    session: Box::new(session("b", Standing::Busy))
                },
            ]
        );
    }
}
