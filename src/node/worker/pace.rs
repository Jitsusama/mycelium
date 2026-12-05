//! The pace of a line a worker can have the node's log say as often
//! as it likes: once a minute a node, and those that went unsaid by
//! their count once that minute is over. A watch that left as its
//! first state was read is said so, and so is a presence that stands
//! or is let go, each at a pace of its own.

use std::time::Duration;

/// How often the node's log says a line of one kind. A worker has it
/// said as often as it likes, so what it can have written there is
/// bounded by time, not by how many times it does.
pub(super) const EVERY: Duration = Duration::from_secs(60);

/// When a node's log last said a line of one kind, how many more have
/// gone unsaid since, and the session of the last of them.
#[derive(Debug, Default)]
pub(super) struct Pace {
    said: Option<tokio::time::Instant>,
    unsaid: u64,
    last: String,
}

/// What the log says of one more of a kind.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Saying {
    /// It is said: none waits to be counted, and none was said within
    /// [`EVERY`].
    Said,
    /// It isn't, and is the first to go unsaid since the last one
    /// said: those unsaid are said together once this long is over
    /// ([`Pace::over`]), so a burst that ends is counted in the log
    /// without another of its kind.
    Later(Duration),
    /// It isn't, and is counted with those said together.
    Counted,
}

impl Pace {
    /// What is said of one for `session` at `now`. It is said where
    /// none was within [`EVERY`] and none waits to be counted, and
    /// then counts as said; one that isn't said is counted, and is
    /// the last of those unsaid. So one that comes as the minute
    /// ends, ahead of the count ([`Pace::over`]), is counted with
    /// those waiting and named as their last, where it would else
    /// take their count onto a line of its own that named none of
    /// them.
    pub(super) fn says(&mut self, now: tokio::time::Instant, session: &str) -> Saying {
        let since = self.said.map(|said| now.saturating_duration_since(said));
        let lately = since.filter(|since| *since < EVERY);
        if self.unsaid == 0 && lately.is_none() {
            self.said = Some(now);
            return Saying::Said;
        }
        self.unsaid += 1;
        session.clone_into(&mut self.last);
        match lately {
            Some(since) if self.unsaid == 1 => Saying::Later(EVERY.saturating_sub(since)),
            _ => Saying::Counted,
        }
    }

    /// How many went unsaid and the session of the last of them,
    /// where [`EVERY`] is over at `now` since the last line said and
    /// any did. They then count as said at `now`, so the next line is
    /// paced from theirs.
    pub(super) fn over(&mut self, now: tokio::time::Instant) -> Option<(u64, String)> {
        let lately = |said| now.saturating_duration_since(said) < EVERY;
        if self.unsaid == 0 || self.said.is_some_and(lately) {
            return None;
        }
        self.said = Some(now);
        let last = std::mem::take(&mut self.last);
        Some((std::mem::take(&mut self.unsaid), last))
    }
}
