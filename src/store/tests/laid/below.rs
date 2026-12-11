//! What a stop's sweep puts away where a presence laid by hand
//! says earlier runs saw its machine gone for less than no time.
//!
//! No store comes to such a figure by itself. Laid by hand beside
//! a mark that stands, it is put away as what this run saw alone,
//! so the runs after count on from that; a figure earlier runs
//! truly left is added to, as it was.
//!
//! No case here runs the memory store, which takes no figure a
//! hand lays, nor a start's sweep, which adds to no such figure.

use super::ahead::laid_with;
use super::*;

const MINUTE: i64 = 60 * 1000;

/// What `stray`'s presence says after a stop's sweep some ten
/// minutes past its drop, seen from that drop, with `earlier` laid
/// as what earlier runs saw: its seen, and what is put away of all
/// runs less the time from the drop to the stop, which this run
/// saw.
fn put_away_over(earlier: i64) -> (Option<Value>, i64) {
    let left = now() - 10 * MINUTE;
    let (_dir, store, _file) = laid_with(&json!({
        "unreachableSince": left,
        "unreachableSeen": left,
        "unreachableSeenFor": earlier,
    }));
    let at = now();
    crate::store::stop_seeing_out_of_reach(&store, at - 60 * MINUTE, at)
        .expect("swept as a node's stop sweeps");
    let held = store.presences();
    assert_eq!(held.len(), 1, "the one presence reads: {held:?}");
    let said = &held[0].body;
    let all = said["unreachableSeenFor"]
        .as_i64()
        .expect("a whole number is put away");
    (said.get("unreachableSeen").cloned(), all - (at - left))
}

// The security read of #2540 (2026-12-11): a figure below nothing
// was added to whole, so one far enough below stayed so through
// every stop, and held the lane and the names kept for its machine
// past their limits.
#[test]
fn a_stop_puts_away_what_its_run_saw_over_a_time_seen_laid_below_nothing() {
    assert_eq!(
        put_away_over(5 * MINUTE),
        (None, 5 * MINUTE),
        "five minutes of earlier runs are added to, as they were"
    );
    for below in [-1, -5 * MINUTE, -1_000_000_000_000_000, i64::MIN] {
        assert_eq!(
            put_away_over(below),
            (None, 0),
            "{below} laid of earlier runs: what this run saw is put away alone"
        );
    }
}
