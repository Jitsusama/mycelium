//! What a count covers past a node's start and what it doesn't: how
//! far the node counts on, what a cell that asks on after the count
//! it read to isn't told where the file rested behind that count,
//! and that one reading from nought reads it. And the bounds a
//! record is held to as it is read and as it rests.

use super::again::{
    of_all, other, padded, refusing, resting, resting_tray, sense, started_again, told_anew_apart,
    told_apart, told_twice,
};
use super::*;

/// Ten minutes, in milliseconds: how long a record that rested waits
/// for its sense to be said again.
const RESTED_FOR: i64 = 10 * 60 * 1000;

/// The most a record takes, in bytes.
const RECORD_TAKES: usize = 64 << 10;

/// What rests in `dir` now, to be put back once more was told.
fn rested_now(dir: &tempfile::TempDir, tray: &Tray) -> Vec<u8> {
    tray.rest().expect("it rests");
    fs::read(dir.path().join("receptors/sensed.json")).expect("read")
}

/// The tray of a node that starts in `dir` with `behind` resting
/// there, as one does whose last moves never rested.
fn started_behind(dir: &tempfile::TempDir, behind: &[u8]) -> Tray {
    fs::write(dir.path().join("receptors/sensed.json"), behind).expect("written");
    let (again, why) = Tray::at(Some(&dir.path().join("receptors")));
    assert_eq!(why, None, "what rested is a tray's");
    again
}

#[test]
fn a_start_counts_on_once_for_each_record_it_takes_up() {
    let (dir, tray) = resting_tray();
    let both = cells(&[("aaaaaa", cell("AAAAAA", &[&sense()])), other(&sense())]);
    tray.stand(&both, 1_000);
    found(&tray, &[line(12, json!({"state": "open"}))], 2);
    let behind = rested_now(&dir, &tray);
    let count = tray.seq();
    // One move more is told both cells, each at a count of its own,
    // and the node is stopped before it rests.
    found(&tray, &[line(12, json!({"checks": "failing"}))], 3);
    let read_to = tray.seq();
    assert_eq!(read_to, count + 2, "a count for each record");
    let again = started_behind(&dir, &behind);
    again.stand(&both, 61_000);
    assert_eq!(
        again.seq(),
        read_to,
        "two records taken up in one gathering count the node on by two, not by one"
    );
    found(&again, &[line(12, json!({"state": "merged"}))], 62);
    let told = (
        read(&again, read_to).len(),
        again.of("bbbbbb", "BBBBBB", read_to, Proof::Alone).len(),
    );
    assert_eq!(
        told,
        (1, 1),
        "so with the file as far behind as the start had records, the next move is past \
         the count either cell read to"
    );
}

#[test]
fn a_start_from_a_file_two_moves_behind_gives_a_count_again_which_a_read_from_nought_tells() {
    let (dir, tray) = told_twice();
    let behind = rested_now(&dir, &tray);
    // Two moves more are told and read, and neither rests.
    found(&tray, &[line(12, json!({"checks": "failing"}))], 4);
    found(&tray, &[line(12, json!({"checks": "pending"}))], 5);
    let read_to = tray.seq();
    let last = read(&tray, 0);
    assert_eq!(last[0]["seq"], json!(read_to), "the cell read both");
    let again = started_behind(&dir, &behind);
    again.stand(&one(&[&sense()]), 61_000);
    let merged = found(&again, &[line(12, json!({"state": "merged"}))], 62);
    assert_eq!(merged.moved, 1);
    assert_eq!(
        (again.seq(), read(&again, read_to)),
        (read_to, vec![]),
        "the start counts on by one for its one sense, so the move takes the count the \
         cell read to, and asking on after that count tells it nothing"
    );
    let stands = read(&again, 0);
    assert_eq!(
        stands[0]["told"][0]["fields"]["state"], "merged",
        "read from nought, the record holds the move: {stands:?}"
    );
    assert_ne!(
        stands[0]["told"][0]["at"], last[0]["told"][0]["at"],
        "at another time than the move last read at that count, which is how a reader \
         that holds what it read knows them apart: {stands:?}"
    );
}

#[test]
fn a_cell_that_reads_from_nought_after_a_start_reads_what_a_lost_move_came_back_to() {
    let (dir, tray) = told_twice();
    let behind = rested_now(&dir, &tray);
    // A move is told and read, never rests, and is taken back while
    // no node runs.
    found(&tray, &[line(12, json!({"checks": "failing"}))], 4);
    let lost = read(&tray, 0);
    assert_eq!(lost[0]["told"][0]["fields"]["checks"], "failing");
    let again = started_behind(&dir, &behind);
    again.stand(&one(&[&sense()]), 61_000);
    let passing = found(&again, &[line(12, json!({"checks": "passing"}))], 62);
    assert_eq!(passing.same, 1, "what the file holds is what is said");
    let read_to = lost[0]["seq"].as_u64().expect("a count");
    assert_eq!(
        read(&again, read_to),
        [json!(null); 0],
        "asking on after the count it read to, the cell is told nothing"
    );
    // No count tells that cell, so it is by reading from nought, as
    // a reader is to once its node began again, that it learns.
    let stands = read(&again, 0);
    assert_eq!(
        stands[0]["told"][0]["fields"]["checks"], "passing",
        "the record reads as the change stands: {stands:?}"
    );
    assert_ne!(
        (&stands[0]["seq"], &stands[0]["told"][0]["at"]),
        (&lost[0]["seq"], &lost[0]["told"][0]["at"]),
        "at another count and time than the lost move's, so one that holds what it \
         read against what it was told knows them apart"
    );
}

#[test]
fn a_record_that_counts_past_its_node_hands_its_cell_no_such_count() {
    let (dir, tray) = told_apart();
    let count = tray.seq();
    let again = started_again(&dir, &tray, |rested| {
        rested["records"][0]["seq"] = json!(99);
    });
    again.stand(&one(&[&of_all()]), 61_000);
    let told = read(&again, 0);
    assert_eq!(
        told[0]["seq"],
        json!(count + 1),
        "its sense is newly taken at the node's next count, so its cell is handed no \
         count past the node's, which every later read would take as nought: {told:?}"
    );
}

#[test]
fn a_record_planted_in_a_shape_no_node_rests_is_newly_taken() {
    type Planted = (&'static str, fn(&mut Value));
    let told = told_anew_apart(|record| {
        record["pad"] = json!("x".repeat(100));
    });
    assert_eq!(told, 0, "a word more than a node rests keeps none from it");
    let planted: [Planted; 4] = [
        ("more than a record takes", |record| {
            record["pad"] = json!("x".repeat(70_000));
        }),
        ("told what is no list", |record| {
            record["told"] = json!("all of it");
        }),
        ("a field moved that is no name", |record| {
            record["told"][0]["changed"] = json!([7]);
        }),
        (
            "a whole second not written as a node writes one",
            |record| {
                record["told"][0]["at"] = json!("1970-01-01T00:00:02+00:00");
            },
        ),
    ];
    for (what, plant) in planted {
        assert_eq!(
            told_anew_apart(plant),
            1,
            "{what}: the sense is newly taken"
        );
    }
}

#[test]
fn a_record_that_waits_at_the_most_one_takes_rests_no_longer_once_its_wait_is_stamped() {
    let (dir, tray) = told_twice();
    let again = started_again(&dir, &tray, |rested| {
        let records = rested["records"].as_array_mut().expect("its records");
        let bare = padded("w0", 0).to_string().len();
        let full = padded("w0", RECORD_TAKES - bare);
        assert_eq!(full.to_string().len(), RECORD_TAKES, "the most one takes");
        records.push(full);
    });
    assert_eq!(again.stand(&BTreeMap::new(), 61_000), None, "two wait");
    let rests = resting(&dir, &again);
    let wants: Vec<&str> = rests
        .iter()
        .filter_map(|one| one["want"].as_str())
        .collect();
    assert_eq!(
        wants,
        ["sense@1"],
        "when it was first left untaken puts it past the most a record takes, so it is \
         passed over as the rest is written, and the one after it rests"
    );
    let line = again.stand(&BTreeMap::new(), 61_000 + RESTED_FOR);
    let line = line.expect("said once none waits");
    let went = "started: 2, of them taken up as rested 0, newly taken 0, let go untaken 2, \
                not ones a node rests 0";
    assert!(
        line.ends_with(went),
        "it was one a node rests as the file was read, at the most and not past it: {line}"
    );
}

#[test]
fn how_the_records_that_rested_went_is_said_once_with_those_no_node_rests() {
    let (dir, tray) = told_twice();
    let again = started_again(&dir, &tray, |rested| {
        let records = rested["records"].as_array_mut().expect("its records");
        records.push(padded("w0", 0));
        records.push(json!({"told": []}));
        records.push(padded("long", 70_000));
    });
    let said = one(&[&sense()]);
    assert_eq!(again.stand(&said, 61_000), None, "one waits yet");
    let line = again.stand(&said, 61_000 + RESTED_FOR);
    let line = line.expect("said once none waits");
    let went = "started: 4, of them taken up as rested 1, newly taken 0, let go untaken 1, \
                not ones a node rests 2";
    assert!(
        line.ends_with(went),
        "one with no name and one past what a record takes are counted as none a node \
         rests: {line}"
    );
    assert_eq!(
        again.stand(&said, 62_000 + RESTED_FOR),
        None,
        "and it is said no more"
    );
}

#[test]
fn a_refusal_rests_why_it_was_refused_within_a_digest_alone() {
    let (dir, tray) = resting_tray();
    let why = "no row of the table opens it";
    tray.stand(&refusing(why, Some("a row is shut")), 1_000);
    let rests = resting(&dir, &tray);
    assert_eq!(rests.len(), 1, "the refusal rests: {rests:?}");
    let rested = fs::read_to_string(dir.path().join("receptors/sensed.json")).expect("read");
    assert!(
        !rested.contains(why) && !rested.contains("a row is shut") && !rested.contains("AAAAAA"),
        "neither why it was refused, what it named nor its cell rests in plain: {rested}"
    );
}
