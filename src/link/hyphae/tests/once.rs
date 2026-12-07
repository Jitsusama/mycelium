//! Proves a look that judges many machines reads each of this
//! machine's quests once for them all: its ledger, the quests named
//! above it and whether it keeps its documents home are the same
//! whichever machine is asked of, and the READMEs and ledgers read
//! over for each machine were most of what a node with many rooms
//! read. What differs by machine, and the judgement, is asked each
//! time, and nothing read outlives the look.

use super::*;

/// One look's asks, each a machine and a quest.
fn look(asked: &[(&str, &str)]) -> Vec<(String, String)> {
    let pair = |(machine, quest): &(&str, &str)| ((*machine).to_owned(), (*quest).to_owned());
    asked.iter().map(pair).collect()
}

#[test]
fn a_look_over_two_machines_reads_each_quest_once() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let places = kept(dir.path());
    let asked = look(&[
        ("osprey", DEEPER),
        ("tern", DEEPER),
        ("osprey", UNDER),
        ("tern", UNDER),
        ("wren", DEEPER),
    ]);
    let asked: Vec<&(String, String)> = asked.iter().collect();
    let reads = Reads::default();
    assert_eq!(
        reaches_each(&places, &asked, &reads),
        [false, true, false, true, false],
        "tern, given the quest above them, reaches both, and no other machine does"
    );
    let mut made = reads.made.take();
    let all = made.len();
    made.sort();
    made.dedup();
    assert_eq!(
        (all, made.contains(&format!("readme {DEEPER}"))),
        (made.len(), true),
        "each ledger and each README's chain is read once a look, however many machines \
         are judged by it: {made:?}"
    );
}

// What is read is thrown away with the look: the next reads the
// quests as they then stand, and a mark that differs by machine is
// never kept at all.
#[test]
fn a_look_reads_the_quests_as_they_stand_then() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let places = kept(dir.path());
    let asked = look(&[("tern", DEEPER), ("osprey", DEEPER)]);
    let asked: Vec<&(String, String)> = asked.iter().collect();
    assert_eq!(reaches_by_marks(&places, &asked), [true, false]);
    quest(&places, UNDER, None);
    assert_eq!(
        reaches_by_marks(&places, &asked),
        [false, false],
        "a README that names no quest above any more is read so at the next look"
    );
    quest(&places, UNDER, Some(GIVEN));
    places.give("osprey", GIVEN).expect("given to osprey");
    assert_eq!(
        reaches_by_marks(&places, &asked),
        [true, true],
        "and a machine given the quest since reaches what hangs under it"
    );
}
