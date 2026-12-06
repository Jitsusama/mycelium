//! What a room is told of the units its own cells sense: asked only
//! by the node's own process, of units this machine opens to every
//! cell, each that moved after the room's count, cut to what one
//! answer holds. And what the node keeps of an ask: the units asked
//! of, five minutes on, so what is said of them meanwhile is held
//! for the room though no cell here senses them, and they stand in
//! the cover a receptor reads.

use std::time::Duration;

use super::*;
use crate::wire::Request;

const SKIFF: &str = "changes/git.example/jsama/skiff";
const OSPREY: &str = "changes/git.example/jsama/osprey";

/// The table `said`, read as a node reads it from a folder of its
/// own under `dir`.
fn opening(dir: &Path, said: &Value) -> Open {
    let folder = dir.join("table");
    fs::create_dir(&folder).expect("its folder");
    let file = folder.join("senses.json");
    fs::write(&file, said.to_string()).expect("written");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).expect("its folder shut");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).expect("it shut");
    let declarers = [0, 65534, rustix::process::getuid().as_raw()];
    let (open, why) = Open::read(Some(&file), &declarers);
    assert_eq!(why, None, "the table is taken");
    open
}

/// A node under `dir` asked by its own process, as a link it keeps
/// asks it, whose table opens tern to every cell, osprey to those
/// in an agent's fence or none, and skiff to those with no fence.
/// It keeps receptors, so it is made in a runtime.
fn asked_by_its_link(dir: &Path) -> Shared<Memory> {
    let table = json!({"open": [TERN], "fenced": [OSPREY], "unfenced": [SKIFF]});
    asked_under(dir, &table)
}

/// A node under `dir` asked by its own process, as a link it keeps
/// asks it, whose table says `table`.
fn asked_under(dir: &Path, table: &Value) -> Shared<Memory> {
    let mut shared = node(dir);
    shared.client = i32::try_from(std::process::id()).ok();
    shared.sensing.tray.opened(&opening(dir, table));
    shared
}

/// What `shared` answers the room wren, asking of `units` of
/// `source` after the count `after`.
fn asks_of(shared: &Shared<Memory>, source: &str, units: &[&str], after: u64) -> Reply {
    asks_as(shared, "wren", source, units, after)
}

/// What `shared` answers `room`, asking of `units` of `source` after
/// the count `after`.
fn asks_as(shared: &Shared<Memory>, room: &str, source: &str, units: &[&str], after: u64) -> Reply {
    shared.answer(Request::RoomSenses {
        room: room.to_owned(),
        source: source.to_owned(),
        units: units.iter().map(|unit| (*unit).to_owned()).collect(),
        after,
        ask: 0,
        opened: 0,
    })
}

/// The lines, the count and the units shut of what `shared` answers
/// wren asking of `units` of changes after `after`.
fn told(shared: &Shared<Memory>, units: &[&str], after: u64) -> (Vec<Value>, u64, Vec<String>) {
    match asks_of(shared, "changes", units, after) {
        Ok(Response::RoomSensed { lines, count, shut }) => (lines, count, shut),
        other => panic!("a room's ask is answered what it senses: {other:?}"),
    }
}

/// The lines of what `shared` answers `room` asking of `units` of
/// changes after `after`.
fn told_to(shared: &Shared<Memory>, room: &str, units: &[&str], after: u64) -> Vec<Value> {
    match asks_as(shared, room, "changes", units, after) {
        Ok(Response::RoomSensed { lines, .. }) => lines,
        other => panic!("a room's ask is answered what it senses: {other:?}"),
    }
}

/// Why `shared` refuses wren asking of `units` of `source`.
fn refused(shared: &Shared<Memory>, source: &str, units: &[&str]) -> String {
    asks_of(shared, source, units, 0).expect_err("it is refused")
}

/// The line a room is told of change `number` of tern holding
/// `fields`, which `ends` or goes on.
fn tells(number: u32, fields: Value, ends: bool) -> Value {
    let mut told = line(number, fields);
    told["ends"] = json!(ends);
    told
}

#[tokio::test]
async fn what_a_room_senses_is_told_only_to_the_nodes_own_process() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut shared = asked_by_its_link(dir.path());
    shared.sensing.tray.stand(&one(&[TERN]), 1_000);
    found(&shared.sensing.tray, &[line(12, json!({"draft": "no"}))], 2);
    let own = shared.client;
    for client in [None, Some(1)] {
        shared.client = client;
        let why = refused(&shared, "changes", &[TERN]);
        assert!(
            why.contains("only to a link this node keeps in its own process"),
            "a client naming a room is told nothing of what it senses, and why says which \
             link is answered, since one the other machine dialled asks from a process of \
             its own: {why}"
        );
    }
    shared.client = own;
    let (lines, ..) = told(&shared, &[TERN], 0);
    assert_eq!(
        lines,
        [tells(12, json!({"draft": "no"}), false)],
        "the node's own process, as a link it keeps there, is answered"
    );
}

#[tokio::test]
async fn a_room_is_told_each_unit_that_moved_after_its_count_lowest_first() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    assert_eq!(
        told(&shared, &[TERN], 0),
        (Vec::new(), 0, Vec::new()),
        "a node holding nothing of what is asked tells nothing, at its own count"
    );
    tray.stand(&one(&[TERN]), 1_000);
    found(tray, &[line(13, json!({"draft": "no"}))], 2);
    found(tray, &[line(12, json!({"draft": "no"}))], 3);
    found(tray, &[line(14, json!({"state": "merged"}))], 4);
    let all = [
        tells(13, json!({"draft": "no"}), false),
        tells(12, json!({"draft": "no"}), false),
        tells(14, json!({"state": "merged"}), true),
    ];
    let (lines, count, shut) = told(&shared, &[TERN], 0);
    assert_eq!(
        lines, all,
        "each held unit beneath the one asked, in the order they moved: a line holds its \
         unit, its fields and whether it ended, as a receptor says one"
    );
    assert_eq!(
        (count, shut),
        (tray.seq(), Vec::new()),
        "with the node's count to ask after next, and nothing shut"
    );
    assert_eq!(
        told(&shared, &[TERN], count),
        (Vec::new(), count, Vec::new()),
        "nothing moved after that count, so nothing is told and the count stands"
    );
    found(tray, &[line(13, json!({"draft": "yes"}))], 5);
    let (lines, later, _) = told(&shared, &[TERN], count);
    assert_eq!(
        (lines, later),
        (vec![tells(13, json!({"draft": "yes"}), false)], tray.seq()),
        "only what moved since is told, whole as it now stands"
    );
    let (lines, ..) = told(&shared, &[&format!("{TERN}/12"), &format!("{TERN}/14")], 0);
    assert_eq!(
        lines,
        [all[1].clone(), all[2].clone()],
        "a room asking of single changes is told of those alone"
    );
    let (lines, ..) = told(&shared, &[TERN, &format!("{TERN}/12"), TERN], 0);
    assert_eq!(lines.len(), 3, "and of each once, however often asked");
    let (lines, count, _) = told(&shared, &[TERN], tray.seq() + 90);
    assert_eq!(
        (lines.len(), count),
        (3, tray.seq()),
        "a count past the node's own is one of a node that began again since, so all is \
         told"
    );
}

#[tokio::test]
async fn a_unit_this_machine_opens_to_no_room_is_said_shut_and_nothing_of_it_told() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    // A cell with no fence on this machine senses skiff, so its node
    // holds what skiff's changes hold.
    tray.stand(&one(&[TERN, SKIFF]), 1_000);
    let skiffs = json!({"unit": format!("{SKIFF}/3"), "fields": {"draft": "no"}});
    found(tray, &[line(12, json!({"draft": "no"})), skiffs], 2);
    let (above, unnamed) = (
        "changes/git.example/jsama",
        "changes/git.example/jsama/heron",
    );
    let one_of_skiffs = format!("{SKIFF}/3");

    let asked = [SKIFF, TERN, above, &one_of_skiffs, unnamed, SKIFF];
    let (lines, count, shut) = told(&shared, &asked, 0);

    assert_eq!(
        lines,
        [tells(12, json!({"draft": "no"}), false)],
        "a room is told only of a unit the table opens to every cell, whatever fence its \
         own cells run in"
    );
    assert_eq!(
        shut,
        [above, unnamed, SKIFF, &one_of_skiffs],
        "each other is said shut, once: a unit open to some fences only, one beneath it, \
         one the table doesn't name, and one above a row, which holds what was never opened"
    );
    assert_eq!(count, tray.seq());
}

#[tokio::test]
async fn an_ask_this_node_cant_answer_is_refused_saying_why_and_no_unit_back() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut unread = node(dir.path());
    unread.client = i32::try_from(std::process::id()).ok();
    let why = refused(&unread, "changes", &[TERN]);
    assert!(
        why.contains("has yet to read its table of senses"),
        "before its table is read a node can't say what it opens, so a room asks again: \
         {why}"
    );
    let shared = asked_by_its_link(dir.path());
    let why = refused(&shared, "mail", &["mail/inbox"]);
    assert!(
        why.contains("changes alone"),
        "a source this node keeps nothing of: {why}"
    );
    let none = [
        ("changes/-tern", &["tern"][..]),
        ("changes/a//bee", &["a/", "bee"]),
        ("mail/inbox", &["mail", "inbox"]),
        ("", &[]),
    ];
    for (none, parts) in none {
        let why = refused(&shared, "changes", &[TERN, none]);
        assert!(
            why.contains("is no unit of changes") && !parts.iter().any(|part| why.contains(part)),
            "{none:?} is no unit of the source asked of, which is said and nothing of the \
             unit, not a part of it or the source it opens with: {why}"
        );
    }
    let many: Vec<String> = (0..1025).map(|number| format!("{TERN}/{number}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let why = refused(&shared, "changes", &many);
    assert!(
        why.contains("at most 1024 units"),
        "more units than one ask names: {why}"
    );
    let (_, _, shut) = told(&shared, &many[..1024], 0);
    assert_eq!(shut.len(), 0, "and as many as one names are taken");
}

#[tokio::test]
async fn an_answer_is_cut_to_what_one_holds_and_says_the_count_to_ask_on_from() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    tray.stand(&one(&[TERN]), 1_000);
    let numbers: Vec<u32> = (1..=1030).collect();
    let says = |fields: &Value| {
        for part in numbers.chunks(1000) {
            let lines: Vec<Value> = part
                .iter()
                .map(|number| line(*number, fields.clone()))
                .collect();
            assert_eq!(found(tray, &lines, 2).moved, part.len());
        }
    };
    says(&json!({"draft": "no"}));

    let (lines, count, _) = told(&shared, &[TERN], 0);

    assert_eq!(lines.len(), 1024, "at most 1,024 lines an answer");
    assert_eq!(
        (&lines[1023], count),
        (&tells(1024, json!({"draft": "no"}), false), 1025),
        "the lowest that moved, and the count its last line moved at, the record's one \
         and a thousand and twenty-four more"
    );
    let (rest, last, _) = told(&shared, &[TERN], count);
    assert_eq!(
        (rest.len(), last),
        (6, tray.seq()),
        "asked on from there, the rest is told, with the node's count"
    );
    // Each change now names twenty failed checks of a hundred letters,
    // so a thousand lines run past what one answer may be written in.
    let names: Vec<String> = (0..20).map(|check| format!("{check:0>100}")).collect();
    says(&json!({"checks": "failing", "failed": names}));
    let (mut after, mut seen, mut answers) = (last, BTreeSet::new(), 0);
    loop {
        let answer = asks_of(&shared, "changes", &[TERN], after);
        let written = serde_json::to_string(&answer).expect("an answer is written");
        assert!(
            written.len() < 1024 * 1024,
            "an answer and its line's end fit in 1 MiB, not {} bytes",
            written.len() + 1
        );
        let Ok(Response::RoomSensed { lines, count, .. }) = answer else {
            panic!("an answer: {answer:?}");
        };
        if lines.is_empty() {
            assert_eq!(count, tray.seq(), "the last says the node's count");
            break;
        }
        assert!(lines.len() < 1024, "cut by its length before its lines");
        for line in &lines {
            assert!(
                seen.insert(line["unit"].to_string()),
                "no unit is told twice: {}",
                line["unit"]
            );
        }
        (after, answers) = (count, answers + 1);
    }
    assert_eq!(
        (seen.len(), answers > 1),
        (1030, true),
        "and asked on from each count in turn, every unit is told"
    );
}

#[tokio::test]
async fn a_node_whose_tray_lanes_say_into_tells_no_room() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    shared.sensing.tray.stand(&one(&[TERN]), 1_000);
    let lines = vec![line(12, json!({"draft": "no"}))];
    let taken = shared.lanes_found("changes".to_owned(), lines).await;
    assert!(
        matches!(taken, Ok(Response::Found { moved: 1, .. })),
        "the lanes' find is taken: {taken:?}"
    );

    let why = refused(&shared, "changes", &[TERN]);

    assert!(
        why.contains("what its lanes say"),
        "a line told a room carries no mark of whose word it is, so a tray that holds \
         the lanes' word, never the source's own, tells a room none of it: {why}"
    );
}

#[tokio::test]
async fn a_unit_open_to_fenced_cells_alone_is_shut_to_a_room() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    // A cell in an agent's fence on this machine senses osprey.
    tray.stand(&one(&[TERN, OSPREY]), 1_000);
    let ospreys = json!({"unit": format!("{OSPREY}/4"), "fields": {"draft": "no"}});
    found(tray, &[line(12, json!({"draft": "no"})), ospreys], 2);

    let (lines, _, shut) = told(&shared, &[OSPREY, TERN], 0);

    assert_eq!(
        (lines, shut),
        (
            vec![tells(12, json!({"draft": "no"}), false)],
            vec![OSPREY.to_owned()]
        ),
        "a room's cells may run more strictly fenced than an agent's, so what is open to \
         fenced cells but not to every cell is shut to it"
    );
}

#[tokio::test]
async fn an_answer_is_cut_to_what_one_holds_with_the_units_it_says_shut() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    tray.stand(&one(&[TERN]), 1_000);
    // Six hundred changes that each name twenty failed checks of a
    // hundred letters run past what one answer may be written in.
    let names: Vec<String> = (0..20).map(|check| format!("{check:0>100}")).collect();
    let lines: Vec<Value> = (1..=600)
        .map(|number| line(number, json!({"checks": "failing", "failed": names})))
        .collect();
    assert_eq!(found(tray, &lines, 2).moved, 600);
    let shut: Vec<String> = (1..=1000).map(|each| format!("{SKIFF}/{each}")).collect();
    let mut asked = vec![TERN];
    asked.extend(shut.iter().map(String::as_str));

    let answer = asks_of(&shared, "changes", &asked, 0);

    let written = serde_json::to_string(&answer).expect("it is written").len() + 1;
    let Ok(Response::RoomSensed { lines, count, shut }) = answer else {
        panic!("an answer: {answer:?}");
    };
    let next = lines[0].to_string().len() + 64;
    assert_eq!(shut.len(), 1000, "each unit shut is named");
    assert!(
        written <= 1024 * 1024 && written + next > 1024 * 1024,
        "with them and its line's end the answer fits in 1 MiB and holds every line that \
         does, not {written} bytes"
    );
    let told_so_far = u64::try_from(lines.len()).expect("a count");
    assert_eq!(count, told_so_far + 1, "its count is its last line's");
    assert_eq!(
        told(&shared, &[TERN], count).0.len(),
        600 - lines.len(),
        "so asked on from there the rest is told"
    );
}

#[tokio::test]
async fn a_room_is_told_of_a_source_the_table_says_as_of_changes() {
    let (room, thread) = (
        "threads/harbour/rooms/C0123ABCD",
        "threads/harbour/rooms/C0123ABCD/1796497200.000200",
    );
    let dir = tempfile::tempdir().expect("a folder");
    let table = json!({"open": ["threads/harbour"], "sources": {"threads": {
        "units": [[["harbour"], ["rooms"], "id"], [["harbour"], ["rooms"], "id", "stamp"]],
        "fields": {"latest": "stamp", "replies": "count"},
    }}});
    let shared = asked_under(dir.path(), &table);
    let tray = &shared.sensing.tray;
    tray.stand(&one(&[room]), 1_000);
    let said = json!({"unit": thread, "fields": {"latest": "1796497260.000300", "replies": 2}});
    let taken = tray.found("threads", &[said], 2_000);
    assert_eq!(taken.map(|found| found.moved), Ok(1), "its line is held");

    let answer = asks_of(&shared, "threads", &[room], 0);

    let fields = json!({"latest": "1796497260.000300", "replies": "2"});
    let line = [json!({"unit": thread, "fields": fields, "ends": false})];
    assert!(
        matches!(&answer, Ok(Response::RoomSensed { lines, .. }) if lines[..] == line),
        "a unit of a source the table says is told as the file at rest says it: {answer:?}"
    );
    let why = refused(&shared, "threads", &[room, TERN]);
    assert!(
        why.contains("is no unit of threads"),
        "and a unit of another source asked beside it refuses the ask: {why}"
    );
}

#[tokio::test]
async fn a_unit_only_a_room_asks_of_is_kept_as_it_is_said_and_told_to_the_room() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    assert_eq!(
        told(&shared, &[TERN], 0),
        (Vec::new(), 0, Vec::new()),
        "no cell here senses tern, so nothing of it is held yet"
    );
    let skiffs = json!({"unit": format!("{SKIFF}/3"), "fields": {"draft": "no"}});
    assert_eq!(
        told_to(&shared, "heron", &[SKIFF], 0),
        [json!(null); 0],
        "and skiff is shut to a room"
    );

    let said = found(tray, &[line(12, json!({"draft": "no"})), skiffs], 2);

    assert_eq!(
        (said.moved, said.unwanted, said.fed.len()),
        (1, 1, 0),
        "a line of what a room asked of is kept though no cell here senses it and none is \
         fed, and one of a unit answered shut is kept for no room"
    );
    assert_eq!(
        told(&shared, &[TERN], 0),
        (
            vec![tells(12, json!({"draft": "no"}), false)],
            1,
            Vec::new()
        ),
        "so the room is told it as it next asks"
    );
}

#[tokio::test(start_paused = true)]
async fn what_a_room_asks_of_is_kept_five_minutes_past_its_ask_and_no_longer() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    told(&shared, &[TERN], 0);
    tokio::time::advance(Duration::from_secs(299)).await;
    assert_eq!(
        found(tray, &[line(12, json!({"draft": "no"}))], 2).moved,
        1,
        "a second short of five minutes after a room asked, what it asked of is kept"
    );
    tokio::time::advance(Duration::from_secs(1)).await;
    let late = found(tray, &[line(12, json!({"draft": "yes"}))], 3);
    assert_eq!(
        (late.moved, late.unwanted),
        (0, 1),
        "at five minutes a room that asked nothing since senses nothing here"
    );
}

#[tokio::test]
async fn a_rooms_later_ask_of_a_source_takes_the_place_of_its_last() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    let change = |number: u32| format!("{TERN}/{number}");
    told(&shared, &[&change(12)], 0);
    told_to(&shared, "heron", &[&change(14)], 0);
    told(&shared, &[&change(13)], 0);
    let says = |draft: &str| {
        let lines = [12, 13, 14].map(|number| line(number, json!({"draft": draft})));
        let said = found(tray, &lines, 2);
        (said.moved, said.unwanted)
    };
    assert_eq!(
        says("no"),
        (2, 1),
        "a room senses what it last asked of and no longer what it asked of before, and \
         another room's ask stands beside it"
    );
    assert_eq!(
        told_to(&shared, "wren", &[], 0),
        [json!(null); 0],
        "a room asking of nothing is told nothing"
    );
    assert_eq!(
        says("yes"),
        (1, 2),
        "and senses nothing after, where the other room's ask stands still"
    );
}

#[tokio::test]
async fn a_unit_a_room_newly_asks_of_is_told_though_it_moved_before_the_rooms_count() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    let (twelve, thirteen) = (format!("{TERN}/12"), format!("{TERN}/13"));
    tray.stand(&one(&[TERN]), 1_000);
    found(tray, &[line(12, json!({"draft": "no"}))], 2);
    found(tray, &[line(13, json!({"draft": "no"}))], 3);
    let (lines, count, _) = told(&shared, &[&twelve], 0);
    assert_eq!(
        (lines.len(), count),
        (1, 3),
        "the room reads to the node's count"
    );

    let both = [twelve.as_str(), thirteen.as_str()];
    let (lines, again, _) = told(&shared, &both, count);

    assert_eq!(
        (lines, again),
        (vec![tells(13, json!({"draft": "no"}), false)], count),
        "a unit it didn't ask of last is told as it stands, though it moved before the \
         count the room read to: the room was never told it"
    );
    assert_eq!(
        told(&shared, &both, count).0,
        [json!(null); 0],
        "and once, since it is asked of now"
    );
    assert_eq!(
        told(&shared, &[&twelve], count).0,
        [json!(null); 0],
        "nor is one beneath what it asked of last new to it"
    );
    assert_eq!(
        told(&shared, &[TERN], count).0.len(),
        2,
        "where one above what it asked of last is, with all beneath it"
    );
}

#[tokio::test]
async fn the_rooms_of_a_node_ask_of_4096_units_between_them_at_most() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let many: Vec<String> = (0..1024).map(|number| format!("{TERN}/{number}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for room in ["wren", "heron", "dipper", "plover"] {
        told_to(&shared, room, &many, 0);
    }
    let why = asks_as(&shared, "siskin", "changes", &many[..1], 0).expect_err("one too many");
    assert!(
        why.contains("at most 4096 units between them") && !why.contains(TERN),
        "a fifth room's one unit is past what a node keeps for its rooms, said with no \
         unit back: {why}"
    );
    assert_eq!(
        told_to(&shared, "wren", &many, 0),
        [json!(null); 0],
        "a room asking again of what it asks of adds nothing"
    );
    told_to(&shared, "plover", &many[..1023], 0);
    assert_eq!(
        told_to(&shared, "siskin", &many[..1], 0),
        [json!(null); 0],
        "and where another asks of one fewer, there is room for the one"
    );
}

#[tokio::test]
async fn a_unit_a_room_asks_of_stays_where_a_full_tray_lets_go_what_no_cell_senses() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let tray = &shared.sensing.tray;
    tray.stand(&one(&[TERN]), 1_000);
    for part in (1..=4096).collect::<Vec<u32>>().chunks(1024) {
        let lines: Vec<Value> = part
            .iter()
            .map(|number| line(*number, json!({"draft": "no"})))
            .collect();
        assert_eq!(found(tray, &lines, 2).moved, 1024, "the tray fills");
    }
    let kept = format!("{TERN}/7");
    assert_eq!(told(&shared, &[&kept], 0).0.len(), 1, "a room asks of one");
    // The cell turns to skiff, so no cell senses any change of tern.
    tray.stand(&one(&[SKIFF]), 3_000);
    let skiffs = json!({"unit": format!("{SKIFF}/3"), "fields": {"draft": "no"}});

    assert_eq!(found(tray, &[skiffs], 4).moved, 1, "room is made for it");

    assert_eq!(
        told(&shared, &[TERN], 0).0,
        [tells(7, json!({"draft": "no"}), false)],
        "what went to make it is what neither a cell nor a room senses"
    );
}

/// The units of the cover `shared` holds, as a receptor is told
/// them.
fn covered(shared: &Shared<Memory>) -> Vec<String> {
    let records = shared.sensing.records().into_values();
    let unit = |record: Value| record["unit"].as_str().map(str::to_owned);
    records
        .map(|record| unit(record).expect("a unit"))
        .collect()
}

#[tokio::test]
async fn a_unit_a_room_asks_of_joins_the_cover_a_receptor_reads_naming_no_room() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let told_of = shared.sensing.told();

    told(&shared, &[TERN, SKIFF], 0);

    assert_eq!(
        covered(&shared),
        [TERN],
        "what the table opens to a room is read for it, and what it shuts isn't"
    );
    assert!(
        told_of.has_changed().expect("the cover is watched"),
        "whoever watches the cover is told it moved"
    );
    let record = shared.sensing.records()[&format!("wanted:{TERN}")].to_string();
    assert!(
        !record.contains("wren"),
        "a record of the cover names no room: {record}"
    );
}

#[tokio::test]
async fn a_unit_a_room_asks_of_stays_in_the_cover_whatever_cells_come_to_sense() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    shared.sensing.keep(one(&[TERN, SKIFF]), 1_000);
    told(&shared, &[TERN], 0);
    assert_eq!(
        covered(&shared),
        [SKIFF, TERN],
        "a unit a cell and a room both want is read once"
    );

    shared.sensing.keep(BTreeMap::new(), 2_000);

    assert_eq!(
        covered(&shared),
        [TERN],
        "a gathering that finds no cell sensing it leaves what a room asks of"
    );
    shared.sensing.keep(one(&[SKIFF]), 3_000);
    shared.sensing.stopped("the store was read short", 4_000);
    shared.sensing.stopped("the store was read short", 64_000);
    assert_eq!(
        covered(&shared),
        [TERN],
        "gatherings stopped a minute lower what cells sense, and nothing a room asks of"
    );
}

#[tokio::test(start_paused = true)]
async fn what_a_room_asked_of_leaves_the_cover_once_it_is_kept_no_longer() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    told(&shared, &[TERN], 0);
    tokio::time::sleep(Duration::from_secs(200)).await;
    told(&shared, &[TERN], 0);
    let mut told_of = shared.sensing.told();

    tokio::time::sleep(Duration::from_secs(299)).await;
    assert_eq!(
        covered(&shared),
        [TERN],
        "a second short of five minutes past its later ask it is read still"
    );
    assert!(
        !told_of.has_changed().expect("the cover is watched"),
        "and the cover hasn't moved, the earlier ask's five minutes passing unsaid"
    );
    tokio::time::sleep(Duration::from_secs(2)).await;

    assert_eq!(
        covered(&shared),
        Vec::<String>::new(),
        "past them a unit no room asks of and no cell senses is read no more"
    );
    assert!(
        told_of.has_changed().expect("the cover is watched"),
        "and whoever watches the cover is told so, with no ask or gathering to say it"
    );
    told_of.mark_unchanged();
    told(&shared, &[TERN], 0);
    tokio::time::sleep(Duration::from_secs(301)).await;
    assert_eq!(
        (covered(&shared), told_of.has_changed().ok()),
        (Vec::new(), Some(true)),
        "a unit asked of anew after all were let go is let go in its turn"
    );
}
