//! What a node that starts again takes up of the records the node
//! before it held: each as it stood, so a node's start is no word to
//! a cell, and nothing of one that is another cell's or sense's.

use super::*;

/// Ten minutes, in milliseconds: how long a record that rested waits
/// for its sense to be said again.
const RESTED_FOR: i64 = 10 * 60 * 1000;

/// A tray that rests in a folder of its own, and the folder.
fn resting_tray() -> (tempfile::TempDir, Tray) {
    let dir = tempfile::tempdir().expect("a folder");
    let (tray, why) = Tray::at(Some(&dir.path().join("receptors")));
    assert_eq!(why, None, "nothing rested there");
    (dir, tray)
}

/// The tray of a node that starts where `tray` rested, once
/// `planted` has had its way with what rests there.
fn started_again(dir: &tempfile::TempDir, tray: &Tray, planted: impl Fn(&mut Value)) -> Tray {
    tray.rest().expect("it rests");
    let file = dir.path().join("receptors/sensed.json");
    let rested = fs::read(&file).expect("read");
    let mut rested: Value = serde_json::from_slice(&rested).expect("an object");
    planted(&mut rested);
    fs::write(&file, rested.to_string()).expect("written");
    let (again, why) = Tray::at(Some(&dir.path().join("receptors")));
    assert_eq!(why, None, "what rested is a tray's");
    again
}

/// What rests as it is.
fn as_it_rests(_: &mut Value) {}

/// The sense these cases say, of change 12's state and checks.
fn sense() -> String {
    format!("{TERN}/12 on=state,checks")
}

/// A tray whose one cell said [`sense`] and was told twice of the
/// change, the second time that its checks moved; with its folder.
fn told_twice() -> (tempfile::TempDir, Tray) {
    let (dir, tray) = resting_tray();
    tray.stand(&one(&[&sense()]), 1_000);
    let opened = json!({"state": "open", "checks": "pending"});
    found(&tray, &[line(12, opened)], 2);
    found(&tray, &[line(12, json!({"checks": "passing"}))], 3);
    (dir, tray)
}

#[test]
fn a_node_that_starts_again_tells_a_cell_nothing_it_was_told_before() {
    let (dir, tray) = told_twice();
    let told = read(&tray, 0);
    assert_eq!(told[0]["told"][0]["changed"], json!(["checks"]), "{told:?}");
    let count = tray.seq();

    let again = started_again(&dir, &tray, as_it_rests);
    let waits = again.told.subscribe();
    again.stand(&one(&[&sense()]), 61_000);
    assert_eq!(
        read(&again, 0),
        told,
        "the record stands as it stood: at its count, told of the change when it was and \
         what moved then"
    );
    assert_eq!(
        read(&again, count),
        [json!(null); 0],
        "so a cell that read it is told nothing"
    );
    assert_eq!(again.seq(), count, "the node counted nothing");
    assert!(
        !waits.has_changed().expect("the tray stands"),
        "and a cell that waits isn't woken"
    );
    // What moved while no node ran is told as what moved, once a
    // receptor says it.
    let merged = found(&again, &[line(12, json!({"state": "merged"}))], 62);
    assert_eq!(merged.moved, 1);
    let since = read(&again, count);
    assert_eq!(
        (&since[0]["state"], &since[0]["told"][0]["changed"]),
        (&json!("ended"), &json!(["state"])),
        "{since:?}"
    );
}

#[test]
fn a_refusal_taken_up_again_is_no_word_to_its_cell() {
    let (dir, tray) = resting_tray();
    let refused = Refused {
        id: "sense@1".to_owned(),
        why: "no row of the table opens it".to_owned(),
        named: None,
    };
    let cell = Cell {
        address: "AAAAAA".to_owned(),
        taken: Vec::new(),
        refused: vec![refused],
        unshown: Vec::new(),
    };
    let refusing = cells(&[("aaaaaa", cell)]);
    tray.stand(&refusing, 1_000);
    let said = read(&tray, 0);
    assert_eq!(said[0]["state"], "refused", "{said:?}");

    let again = started_again(&dir, &tray, as_it_rests);
    again.stand(&refusing, 61_000);
    assert_eq!(read(&again, 0), said, "it stands as it stood");
    assert_eq!(
        (read(&again, 1), again.seq()),
        (Vec::new(), 1),
        "refused at the count it was, and the node counted nothing"
    );
}

#[test]
fn a_record_taken_up_again_is_told_what_its_change_holds_now() {
    let (dir, tray) = told_twice();
    // No word to a sense of state and checks, so the record stands
    // where it stood while the change moves on.
    found(&tray, &[line(12, json!({"comments": 4}))], 4);
    let told = read(&tray, 0);
    assert_eq!(
        told[0]["told"][0]["fields"].get("comments"),
        None,
        "{told:?}"
    );
    let (record, count) = (told[0]["seq"].clone(), tray.seq());

    let again = started_again(&dir, &tray, as_it_rests);
    again.stand(&one(&[&sense()]), 61_000);
    let stood = read(&again, 0);
    assert_eq!(
        (&stood[0]["seq"], again.seq()),
        (&record, count),
        "it moved at no count, and neither did the node"
    );
    assert_eq!(
        (&stood[0]["told"][0]["at"], &stood[0]["told"][0]["changed"]),
        (&told[0]["told"][0]["at"], &told[0]["told"][0]["changed"]),
        "told when it was, of what moved then"
    );
    assert_eq!(
        stood[0]["told"][0]["fields"],
        json!({"state": "open", "checks": "passing", "comments": "4"}),
        "with what the change rests as holding, which no cell's record rests"
    );
}

#[test]
fn a_record_that_went_rests_no_longer() {
    let (dir, tray) = told_twice();
    tray.rest().expect("it rests");
    tray.stand(&BTreeMap::new(), 4_000);
    assert!(
        tray.unrested(),
        "a sense no longer said leaves what rests of its record to be written away"
    );
    let count = tray.seq();
    let again = started_again(&dir, &tray, as_it_rests);
    again.stand(&one(&[&sense()]), 61_000);
    assert_eq!(
        again.seq(),
        count + 1,
        "said again after the node started, it is newly taken"
    );
}

#[test]
fn a_sense_said_again_within_ten_minutes_takes_its_record_up() {
    let (dir, tray) = told_twice();
    let count = tray.seq();
    let again = started_again(&dir, &tray, as_it_rests);
    // Senses wait their turn to be taken, so a first gathering may
    // hold none of a cell's.
    again.stand(&BTreeMap::new(), 61_000);
    again.stand(&one(&[&sense()]), 61_000 + RESTED_FOR - 1);
    assert_eq!(
        (read(&again, count), again.seq()),
        (Vec::new(), count),
        "a record waits for its sense as long as senses wait their turn"
    );
}

/// What a node that starts where [`told_twice`] rested counts to once
/// AAAAAA's one sense is said again as `said` by `cells`, the file
/// first changed by `planted`; and that node's count as it started.
fn counted_on(said: &BTreeMap<String, Cell>, planted: impl Fn(&mut Value)) -> (u64, u64) {
    let (dir, tray) = told_twice();
    let count = tray.seq();
    let again = started_again(&dir, &tray, planted);
    again.stand(said, 61_000);
    (again.seq(), count)
}

#[test]
fn a_record_that_rested_is_taken_up_by_no_other_cell_or_sense() {
    let other = cells(&[("aaaaaa", cell("BBBBBB", &[&sense()]))]);
    let (counted, count) = counted_on(&other, as_it_rests);
    assert_eq!(
        counted,
        count + 1,
        "another cell kept by that session, its want going by that id, is newly taken"
    );
    let narrowed = one(&[&format!("{TERN}/12 on=state")]);
    let (counted, count) = counted_on(&narrowed, as_it_rests);
    assert_eq!(counted, count + 1, "and so is another sense of that cell");
    let kept_by_another = cells(&[("bbbbbb", cell("AAAAAA", &[&sense()]))]);
    let (counted, count) = counted_on(&kept_by_another, as_it_rests);
    assert_eq!(counted, count + 1, "and that cell kept by another session");
}

#[test]
fn a_record_planted_as_no_node_rests_one_is_newly_taken() {
    type Planted = (&'static str, fn(&mut Value));
    let planted: [Planted; 7] = [
        ("a count past the node's", |record| {
            record["seq"] = json!(99);
        }),
        ("no count", |record| {
            record["seq"] = json!("3");
        }),
        ("a unit told past the record's count", |record| {
            record["told"][0]["seq"] = json!(99);
        }),
        ("a time that is none", |record| {
            record["told"][0]["at"] = json!("yesterday");
        }),
        ("a time not to the second", |record| {
            record["told"][0]["at"] = json!("1970-01-01T00:00:03.5Z");
        }),
        ("a field moved that the change doesn't hold", |record| {
            record["told"][0]["changed"] = json!(["title"]);
        }),
        ("a unit the sense isn't of", |record| {
            record["told"][0]["unit"] = json!(format!("{TERN}/13"));
        }),
    ];
    for (what, plant) in planted {
        let (counted, count) = counted_on(&one(&[&sense()]), |rested| {
            if let Some(record) = rested.get_mut("records").and_then(|all| all.get_mut(0)) {
                plant(record);
            }
        });
        assert_eq!(counted, count + 1, "{what}: the sense is newly taken");
    }
}

#[test]
fn a_record_no_sense_takes_up_in_ten_minutes_is_let_go() {
    let (dir, tray) = told_twice();
    let count = tray.seq();
    let again = started_again(&dir, &tray, as_it_rests);
    again.stand(&BTreeMap::new(), 61_000);
    again.stand(&one(&[&sense()]), 61_000 + RESTED_FOR);
    assert_eq!(
        again.seq(),
        count + 1,
        "a sense said ten minutes after the node's first gathering is newly taken"
    );
}
