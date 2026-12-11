//! How often an agent's carry of one session may fail before its next
//! order waits, counted from the record of carries. The node asks it
//! as it judges an agent's carry; this only counts.

use jiff::{SignedDuration, Timestamp};

use super::kept::{Kept, failed_at};

/// The most carries of one session from one machine that may fail
/// within [`WITHIN`] before an agent's next order of its carry waits
/// ([`again`]). Each one that fails with nothing started closes the
/// session and has its node start it again where it was, a start no
/// limit on new work counts, so an agent ordering the same carry over
/// and over would close and start one session without end.
pub const MOST: usize = 3;

/// How far back [`again`] counts a session's failed carries, by when
/// each was ordered.
pub const WITHIN: SignedDuration = SignedDuration::from_hours(1);

/// When an agent may next order the carry of `session` from `machine`,
/// as from `now`, where `kept` holds [`MOST`] carries of it from there
/// that this machine's node kept as failed ([`failed_at`]), each
/// ordered within [`WITHIN`] before `now`: once the oldest of the
/// newest [`MOST`] of them is that long ordered. None where fewer
/// failed, so the order goes ahead. One dated after `now` counts for
/// nothing, as a clock set back would leave it, and neither does a
/// carry that didn't fail. One its session refused is kept as failed
/// as any is, and counts.
#[must_use]
pub fn again(kept: &[Kept], (session, machine): (&str, &str), now: Timestamp) -> Option<Timestamp> {
    let mut failed: Vec<Timestamp> = kept
        .iter()
        .filter(|one| one.said("session") == session && one.said("from") == machine)
        .filter(|one| failed_at(one).is_some())
        .map(|one| one.at)
        .filter(|at| *at <= now && now.duration_since(*at) < WITHIN)
        .collect();
    failed.sort_unstable_by_key(|at| std::cmp::Reverse(*at));
    let oldest = failed.get(MOST.checked_sub(1)?)?;
    oldest.checked_add(WITHIN).ok()
}
