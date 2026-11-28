//! What one end's Have says of the messages it lists, and what this end
//! hears again of those it holds.
//!
//! Each end works out its link's reach on its own, from when it last
//! heard the other, so the two can differ: an end whose record of the
//! last link is older, or missing, reaches further back. It offered then
//! every message between the two reaches, which the other end mostly
//! holds, though it left them out of its Have as older than what it
//! listed. A Have says where its list begins, and an end whose list
//! begins earlier than the other's reach lists what it holds from there
//! up to that reach in a second list, so the other end offers only what
//! neither list names. Nothing is skipped on a guess: a message may reach
//! an end late, from a third machine or a slow writer, with an id older
//! than the other end's list, and that end still owes it. An end that
//! says where its list begins but never sends the second list is offered
//! everything within reach once a keep has passed.
//!
//! A worker can't write over a message this machine holds, so each such
//! message it said was refused with a line of its own, a bout of a
//! thousand lines at every link-up, which buried the refusals that
//! mattered. One said just as this machine holds it is counted instead,
//! and told in one line.

use std::time::Duration;

use serde_json::Value;

/// How the other end's Have's list stands beside this end's reach.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Listed {
    /// It begins where this end's reach does, or says nowhere, as an older
    /// end's does, so this end offers all its reach holds that it lacks.
    Whole,
    /// It begins later, at this: the other end lists what it holds from
    /// before in a second list, and until it does, or a keep has passed,
    /// this end offers only what was sent since.
    Later(i64),
    /// It begins earlier, at this, so this end lists what it holds from
    /// then up to its own reach, for the other end to offer only what it
    /// lacks of those.
    Earlier(i64),
}

/// How the other end's Have, whose list begins at `since` if it says,
/// stands beside this end's `reach`.
pub(super) fn listed(reach: i64, since: Option<i64>) -> Listed {
    match since {
        Some(since) if since > reach => Listed::Later(since),
        Some(since) if since < reach => Listed::Earlier(since),
        _ => Listed::Whole,
    }
}

/// The ids among `ids` sent before `reach`, which this end's own Have
/// left out.
pub(super) fn before(ids: Vec<String>, reach: i64) -> Vec<String> {
    ids.into_iter()
        .filter(|id| crate::store::folders::sent_at(id).is_some_and(|at| at < reach))
        .collect()
}

/// A link waiting for the other end's second list: what it holds sent
/// before its Have's list began.
#[derive(Debug)]
pub(super) struct Unlisted {
    /// Where the other end's Have's list began.
    before: i64,
    /// When this end began to wait.
    since: tokio::time::Instant,
}

impl Unlisted {
    /// Waiting from now for what the other end holds from before `before`.
    pub(super) fn new(before: i64) -> Self {
        Self {
            before,
            since: tokio::time::Instant::now(),
        }
    }

    /// Where this end's offer begins while it waits, from its own `reach`.
    pub(super) fn offered_from(&self, reach: i64) -> i64 {
        reach.max(self.before)
    }

    /// Whether this end has waited `within` and heard no second list, as
    /// from an end that says where its list begins but sends none: it is
    /// offered everything within reach, since nothing owed may be cut.
    pub(super) fn given_up(&self, within: Duration) -> bool {
        self.since.elapsed() >= within
    }
}

/// Whether a worker's message `said` is the one this machine holds as
/// `held`: the same, as when it hands back one this machine's sessions
/// sent, or the same as this machine kept it from the worker `worker`, as
/// when it hands back one of its own.
pub(super) fn held_as_said(held: &Value, said: &Value, worker: &str) -> bool {
    held == said || *held == super::said_on_worker(said.clone(), worker)
}

/// How many messages the other end said again that this machine holds as
/// they were said, since the log last told of them.
#[derive(Debug, Default)]
pub(super) struct HeldAgain {
    count: u64,
}

impl HeldAgain {
    /// Counts one more.
    pub(super) fn count(&mut self) {
        self.count += 1;
    }

    /// The line telling of those counted since it was last told, as said by
    /// `other`, if any were, and counts again from none.
    pub(super) fn told(&mut self, other: &str) -> Option<String> {
        let count = std::mem::take(&mut self.count);
        let messages = if count == 1 { "message" } else { "messages" };
        (count > 0).then(|| {
            format!(
                "{other} said {} {messages} this machine holds already, taken as said",
                grouped(count)
            )
        })
    }
}

/// `count` in digits grouped by thousands, as a person reads a number.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_have_is_listed_whole_later_or_earlier_than_this_ends_reach() {
        assert_eq!(listed(1_000, Some(5_000)), Listed::Later(5_000), "later");
        assert_eq!(
            listed(5_000, Some(1_000)),
            Listed::Earlier(1_000),
            "earlier"
        );
        assert_eq!(listed(1_000, Some(1_000)), Listed::Whole, "at the reach");
        assert_eq!(listed(1_000, None), Listed::Whole, "an older end's");
    }

    #[test]
    fn only_what_was_sent_before_the_reach_is_listed_again() {
        let ids = [
            "900-WREN01-1-0",
            "999-WREN01-1-1",
            "1000-WREN01-1-2",
            "unread",
        ];
        let ids = ids.map(str::to_owned).to_vec();
        assert_eq!(before(ids, 1_000), ["900-WREN01-1-0", "999-WREN01-1-1"]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_end_waits_a_while_for_a_second_list_and_then_offers_all() {
        let unlisted = Unlisted::new(5_000);
        assert_eq!(unlisted.offered_from(1_000), 5_000, "from the Have's start");
        assert_eq!(unlisted.offered_from(9_000), 9_000, "or this end's reach");
        let minute = Duration::from_secs(60);
        assert!(!unlisted.given_up(minute), "not at once");
        tokio::time::advance(minute).await;
        assert!(unlisted.given_up(minute), "but once it has waited");
    }

    #[test]
    fn a_message_is_held_as_said_as_it_was_sent_or_as_it_was_kept_from_the_worker() {
        let sent = json!({"id": "1-WRENAA-1-0", "from": "WRENAA", "text": "hello"});
        let kept = super::super::said_on_worker(sent.clone(), "tern");
        let changed = json!({"id": "1-WRENAA-1-0", "from": "WRENAA", "text": "goodbye"});

        assert!(held_as_said(&sent, &sent, "tern"), "one this machine sent");
        assert!(held_as_said(&kept, &sent, "tern"), "one the worker sent");
        assert!(!held_as_said(&sent, &changed, "tern"), "one written over");
        assert!(
            !held_as_said(&kept, &changed, "tern"),
            "one of its own written over"
        );
        assert!(
            !held_as_said(&kept, &sent, "kestrel"),
            "one kept from another worker"
        );
    }

    #[test]
    fn many_messages_held_already_are_told_in_one_line() {
        let mut held = HeldAgain::default();
        for _ in 0..1_087 {
            held.count();
        }

        assert_eq!(
            held.told("tern").as_deref(),
            Some("tern said 1,087 messages this machine holds already, taken as said")
        );
        assert_eq!(held.told("tern"), None, "none are told twice");
    }

    #[test]
    fn one_message_held_already_is_told_as_one() {
        let mut held = HeldAgain::default();
        held.count();

        assert_eq!(
            held.told("tern").as_deref(),
            Some("tern said 1 message this machine holds already, taken as said")
        );
    }

    #[test]
    fn a_count_is_grouped_by_thousands() {
        let counts = [0, 7, 999, 1_000, 12_345, 1_234_567].map(grouped);
        assert_eq!(counts, ["0", "7", "999", "1,000", "12,345", "1,234,567"]);
    }
}
