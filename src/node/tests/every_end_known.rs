//! What the record of every end a node keeps can't know, beside
//! the cases of [`super::every_end`]: a presence the store left out
//! of a reading, and a record that began past the clock. And where
//! a fault made by hand in that record lived through those cases: a
//! file that says no beginning, an ask before the node looked, a
//! session that runs again with nothing new said, a mark that can't
//! be read, a look that changes nothing, a session coming back
//! through a turn, and a node started over a line that left at the
//! last time there is. And a session a held program only said a
//! presence of, which its hold's end says nothing of.

use super::every_end::{began, ended, looks, session};
use super::told_lost::{ended_here, started};
use super::*;

/// A time `days` ago, as a line of the file says one.
fn seen(days: i64) -> String {
    let at = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(24 * days);
    at.to_string()
}

/// Lays `lines` as the file of ends kept in `dir`.
fn laid(dir: &Path, lines: &[Value]) {
    let said: String = lines.iter().map(|line| line.to_string() + "\n").collect();
    fs::write(dir.join("ends-work.jsonl"), said).expect("the file");
}

// Our round on #1687 (F1, F7, F15, F22): the store knows nothing of
// a session in two ways. A reading that came up short blinds the
// record; one that left a presence file out, as a file it may not
// open, gave up on or found cut short, is whole all the same, and
// its session is in no list: its kept end passed for ended still.
#[tokio::test]
async fn no_end_is_told_while_a_presence_is_left_out_of_the_reading() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    session(&store, "0e51", false, 0, &json!({}));
    session(&store, "0e52", false, 0, &json!({}));
    let skiff = started(dir.path(), &store);
    assert_eq!(ended(&skiff), ["0e51", "0e52"], "both ended");

    store.give_up_presences(&["0e52"]);
    skiff.read_sessions();
    assert!(ended(&skiff).is_empty(), "none as it is asked");
    looks(&skiff);
    assert!(ended(&skiff).is_empty(), "nor once the node looked");

    store.give_up_presences(&[]);
    looks(&skiff);
    assert_eq!(
        ended(&skiff),
        ["0e51", "0e52"],
        "each is once every presence reads"
    );
}

// The same round (F5, F10, F19, F24): a record that says it began
// later than the node's clock reads notes no end until then, so the
// log says so as the node starts over it.
#[tokio::test]
async fn a_record_that_began_past_the_clock_is_said_in_the_log() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), -1);
    let store = Memory::default();
    let _skiff = started(dir.path(), &store);
    let said = crate::lines::said();
    assert!(
        said.iter()
            .any(|line| line.contains("later than this node's clock reads")),
        "the log says the record began past the clock: {said:?}"
    );
}

// The file every node held on 8 December 2026 says no beginning: it
// kept who ended and who left, and nothing says since when. None of
// it is kept, and the record begins as the node starts over it.
#[tokio::test]
async fn a_file_that_says_no_beginning_keeps_none_of_its_lines() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    laid(
        dir.path(),
        &[
            json!({"session": "0e58", "since": seen(1), "at": seen(1), "why": "ended"}),
            json!({"session": "0e59", "since": seen(1), "at": seen(1), "left": seen(1)}),
        ],
    );
    let store = Memory::default();
    let skiff = started(dir.path(), &store);
    assert!(
        ended(&skiff).is_empty(),
        "an end it says with no beginning is none this node knows"
    );
    let kept = fs::read_to_string(dir.path().join("ends-work.jsonl")).expect("the file");
    let first: Value = serde_json::from_str(kept.lines().next().unwrap_or_default())
        .expect("its first line reads");
    assert!(first["began"].is_string(), "it begins now: {kept}");
    assert!(!kept.contains("0e5"), "and keeps neither line: {kept}");
}

// A line kept says what was so when a node last looked, which may be
// a node that ran before this one: none is told until this one has
// looked for itself.
#[tokio::test]
async fn no_end_the_file_keeps_is_told_before_the_node_looks() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    laid(
        dir.path(),
        &[
            json!({"began": seen(2)}),
            json!({"session": "0e58", "since": seen(1), "at": seen(1), "why": "ended"}),
        ],
    );
    let store = Memory::default();
    let processes = Processes::Folder("/nowhere/proc".into()).unattended();
    let skiff = holding_skiff(dir.path(), store.clone(), None, processes);
    assert!(ended(&skiff).is_empty(), "none before it looks");
    looks(&skiff);
    assert_eq!(ended(&skiff), ["0e58"], "and it is told once it has");
}

// A session that runs again with nothing new said, as one whose
// process was taken for gone and is back, stands: what it last said
// being as it was kept is not enough to say it ended still.
#[tokio::test]
async fn a_session_that_runs_again_with_nothing_new_said_is_no_end() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    let at = json!({"at": seen(0)});
    session(&store, "0e51", false, 0, &at);
    let skiff = started(dir.path(), &store);
    assert_eq!(ended(&skiff), ["0e51"], "it ended");
    session(&store, "0e51", true, 0, &at);
    skiff.read_sessions();
    assert!(ended(&skiff).is_empty(), "it runs, so it is no end");
}

// Machine security's cases (20de1259): a mark of a park that is no
// small plain file, and park markers the node can't list, each say
// nothing of who is parked, so none is told until they read again.
#[tokio::test]
async fn a_mark_or_the_markers_that_cant_be_read_stop_every_end_until_they_read() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    session(&store, "0e51", false, 0, &json!({}));
    let held = dir.path().join("held");
    fs::create_dir_all(&held).expect("the holds' folder");
    let mut skiff = started(dir.path(), &store);
    skiff.parked = dir.path().join("parked");
    fs::create_dir_all(&skiff.parked).expect("the markers' folder");
    looks(&skiff);
    assert_eq!(ended(&skiff), ["0e51"], "it is told while all reads");

    let mark = held.join("5e551053.kept");
    fs::write(&mark, "0".repeat(4097)).expect("a mark past what one holds");
    looks(&skiff);
    assert!(ended(&skiff).is_empty(), "none while a mark is too long");
    fs::remove_file(&mark).expect("the mark goes");
    looks(&skiff);
    assert_eq!(
        ended(&skiff),
        ["0e51"],
        "and it is told again once it reads"
    );

    let shut = fs::Permissions::from_mode(0o000);
    fs::set_permissions(&skiff.parked, shut).expect("the markers shut");
    looks(&skiff);
    let told = ended(&skiff);
    let open = fs::Permissions::from_mode(0o700);
    fs::set_permissions(&skiff.parked, open).expect("the markers open");
    assert!(told.is_empty(), "none while the markers can't be listed");
    looks(&skiff);
    assert_eq!(
        ended(&skiff),
        ["0e51"],
        "and it is told again once they can"
    );
}

// A look that changes nothing writes nothing: the file is the one it
// was, not one written again to say the same.
#[tokio::test]
async fn a_look_that_changes_nothing_leaves_the_file_as_it_stood() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    session(&store, "0e51", false, 0, &json!({}));
    let skiff = started(dir.path(), &store);
    let file = dir.path().join("ends-work.jsonl");
    let stood = fs::metadata(&file).expect("the file").ino();
    looks(&skiff);
    looks(&skiff);
    assert_eq!(
        fs::metadata(&file).expect("the file").ino(),
        stood,
        "it was put whole no second time"
    );
}

// A session coming back through a turn stands to the look as to the
// ask: the look forgets it, so nothing kept says it ended once its
// turn is done and before its pi says it runs.
#[tokio::test]
async fn a_look_forgets_a_session_coming_back_through_a_turn() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    session(&store, "0e55", false, 0, &json!({}));
    let skiff = started(dir.path(), &store);
    let file = dir.path().join("ends-work.jsonl");
    let kept = fs::read_to_string(&file).expect("the file");
    assert!(kept.contains("0e55"), "it is kept as ended: {kept}");
    let sessions = skiff.lock().state.sessions();
    let _asked = {
        let mut inner = skiff.lock();
        inner
            .turns
            .ask("0e55", &sessions, tokio::time::Instant::now())
    };
    looks(&skiff);
    let kept = fs::read_to_string(&file).expect("the file");
    assert!(!kept.contains("0e55"), "the look forgot it: {kept}");
}

// Our round on #1687 (council 000007, F9): a line that left is
// written with the latest its session could have spoken here, which
// another machine's word can put at the last time there is. A node
// started again over that line reads it, and stops at nothing.
#[tokio::test]
async fn a_node_starts_over_a_line_that_left_at_the_last_time_there_is() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    let (holder, program) = holds_for_real(&held, "5e551072");
    let_go.0.extend([holder, program]);
    let says = json!({"session": "01a30000-0000-7000-8000-000000000e72", "addresses": ["0E72"], "groups": [],
                      "busy": false, "state": "listening",
                      "at": jiff::Timestamp::now().to_string(),
                      "owner": {"pid": std::process::id()},
                      "wake": held.join("5e551072.wake")});
    store.start_here("01a30000-0000-7000-8000-000000000e72", says, true);
    let skiff = started(dir.path(), &store);
    fs::remove_file(held.join("5e551072.json")).expect("its record goes");
    ended_here(
        dir.path(),
        "5e551072",
        0,
        &json!({"code": 0, "asked": true}),
    );
    store
        .remove_own_presence("01a30000-0000-7000-8000-000000000e72")
        .expect("its presence goes");
    let there = json!({"session": "01a30000-0000-7000-8000-000000000e72", "addresses": ["0E72"], "groups": [],
                       "busy": false, "state": "listening",
                       "at": jiff::Timestamp::MAX.to_string()});
    store.start_elsewhere("01a30000-0000-7000-8000-000000000e72", "kestrel", there);
    looks(&skiff);
    let file = dir.path().join("ends-work.jsonl");
    let kept = fs::read_to_string(&file).expect("the file");
    let line = (kept.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["session"] == "01a30000-0000-7000-8000-000000000e72")
        .unwrap_or_else(|| panic!("the one that went on is kept: {kept}"));
    assert_eq!(
        line["until"],
        jiff::Timestamp::MAX.to_string(),
        "as having left by the last time there is: {line}"
    );
    drop(skiff);

    let again = started(dir.path(), &store);
    assert!(
        ended(&again).is_empty(),
        "and a node started over it reads on"
    );
    let kept = fs::read_to_string(&file).expect("the file");
    assert!(
        kept.contains("01a30000-0000-7000-8000-000000000e72"),
        "keeping the line: {kept}"
    );
}

/// Holds for real, as `hold`, a program that says a presence of
/// `session` on skiff, as a room's worker socket takes one from any
/// process of a hold: the node's own word of which hold it runs in.
fn said_in(store: &Memory, folder: &Path, hold: &str, session: &str, let_go: &mut LetGo) {
    let (holder, program) = holds_for_real(folder, hold);
    let_go.0.extend([holder, program]);
    let says = json!({"session": session, "addresses": [session.to_ascii_uppercase()],
                      "groups": [], "busy": false, "state": "listening",
                      "at": jiff::Timestamp::now().to_string(),
                      "owner": {"pid": std::process::id()},
                      "wake": folder.join(format!("{hold}.wake"))});
    store.start_here(session, says, true);
}

/// Ends the hold `hold` kept in `dir` as asked, its presence of
/// `session` let go as a room's node lets a seat's go.
fn over(dir: &Path, store: &Memory, hold: &str, session: &str) {
    fs::remove_file(dir.join("held").join(format!("{hold}.json"))).expect("its record goes");
    ended_here(dir, hold, 0, &json!({"code": 0, "asked": true}));
    store
        .remove_own_presence(session)
        .expect("its presence goes");
}

// Our round on the answer by id (council 000011, F13): a program a
// hold runs says a presence of any id it likes on a room's worker
// socket. The session then stood here, so the look forgot what the
// record kept of it, a line that it left too; it was the one last
// seen running in that hold; and when the hold ended, the hold's end
// was noted as that session's. So a lane that knew the id of a
// session carried away, or of one this node knew nothing of, had it
// told ended here, and what was held in its name purged.
#[tokio::test]
async fn a_session_a_held_program_only_said_is_not_ended_at_its_holds_end() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    // One carried to kestrel a day ago, one this node never knew,
    // and one whose id says it began long before any hold here.
    let (carried, unknown, older) = ("0e91", "0e92", "01900000-0000-7000-8000-000000000e93");
    laid(
        dir.path(),
        &[
            json!({"began": seen(2)}),
            json!({"session": carried, "since": seen(1), "at": seen(1), "until": seen(1),
                   "to": "kestrel"}),
        ],
    );
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    let holds = [
        ("5e551081", carried),
        ("5e551082", unknown),
        ("5e551083", older),
    ];
    for (hold, session) in holds {
        said_in(&store, &held, hold, session, &mut let_go);
    }
    let skiff = started(dir.path(), &store);
    looks(&skiff);
    for (hold, session) in holds {
        over(dir.path(), &store, hold, session);
    }
    looks(&skiff);
    let told = ended(&skiff);
    assert!(
        told.is_empty(),
        "a hold's end is the end of no session a program only said in it: {told:?}"
    );
    let kept = fs::read_to_string(dir.path().join("ends-work.jsonl")).expect("the file");
    let line = (kept.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["session"] == carried)
        .unwrap_or_else(|| panic!("the one carried away is kept: {kept}"));
    assert_eq!(
        (&line["to"], line["why"].is_null()),
        (&json!("kestrel"), true),
        "as having left for kestrel still: {line}"
    );
}

// The other side of the case above: a hold's end is still the end of
// the session it ran as its own. One whose id says it began in the
// hold, as a seat's pi makes it; and one begun long before that a
// start this node let go ahead brought back into the hold, as its
// book says, which is how a session resumed or carried in arrives.
#[tokio::test]
async fn a_holds_end_is_the_end_of_one_begun_in_it_or_brought_back_into_it() {
    use super::told_lost::booked;
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let (begun, brought) = ("01a30000-0000-7000-8000-000000000e95", "0e96");
    booked(
        dir.path(),
        "skiff",
        "5e551086",
        &json!({"reopens": brought}),
    );
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    let holds = [("5e551085", begun), ("5e551086", brought)];
    for (hold, session) in holds {
        said_in(&store, &held, hold, session, &mut let_go);
    }
    let skiff = started(dir.path(), &store);
    looks(&skiff);
    for (hold, session) in holds {
        over(dir.path(), &store, hold, session);
    }
    looks(&skiff);
    let mut kept = ended(&skiff);
    kept.sort();
    assert_eq!(
        kept,
        [begun, brought],
        "each hold's own session ended with it"
    );
}

// A hold older than a session may say it too, and that session's id
// then says it began no earlier than the hold did. One kept as
// having left is not that hold's own all the same: its line stays,
// and the hold's end is the end of nothing.
#[tokio::test]
async fn one_kept_as_left_is_not_ended_by_a_hold_older_than_it_that_said_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let carried = "01a30000-0000-7000-8000-000000000e97";
    laid(
        dir.path(),
        &[
            json!({"began": seen(2)}),
            json!({"session": carried, "since": seen(1), "at": seen(1), "until": seen(1),
                   "to": "kestrel"}),
        ],
    );
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    said_in(&store, &held, "5e551087", carried, &mut let_go);
    let skiff = started(dir.path(), &store);
    looks(&skiff);
    over(dir.path(), &store, "5e551087", carried);
    looks(&skiff);
    let told = ended(&skiff);
    assert!(
        told.is_empty(),
        "one that left is ended by no hold that only said it: {told:?}"
    );
    let kept = fs::read_to_string(dir.path().join("ends-work.jsonl")).expect("the file");
    let line = (kept.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["session"] == carried)
        .unwrap_or_else(|| panic!("the one carried away is kept: {kept}"));
    assert_eq!(
        (&line["to"], line["why"].is_null()),
        (&json!("kestrel"), true),
        "as having left for kestrel still: {line}"
    );
}

// A session began in one hold. Where two holds that are over each
// last ran one session and its id places it in both, one of them
// only said it, as a program may the moment the other lets it go,
// and which can't be told: neither end is noted as the session's.
#[tokio::test]
async fn one_two_holds_say_they_began_is_ended_by_neither() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let seat = "01a30000-0000-7000-8000-000000000e99";
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    said_in(&store, &held, "5e551089", seat, &mut let_go);
    let skiff = started(dir.path(), &store);
    looks(&skiff);
    // Its hold ends, and a program of another says its id before
    // the node looks again.
    over(dir.path(), &store, "5e551089", seat);
    said_in(&store, &held, "5e55108a", seat, &mut let_go);
    looks(&skiff);
    over(dir.path(), &store, "5e55108a", seat);
    looks(&skiff);
    let told = ended(&skiff);
    assert!(
        told.is_empty(),
        "which hold it began in can't be told, so neither end is its: {told:?}"
    );
}

// A seat carried away from its own hold: the hold's end comes first
// and the mark that kestrel started it comes later. Each look after
// judges that same end again, which is how the record learns where
// the seat went, so the hold's end must stay the seat's own though
// the record keeps it as having left.
#[tokio::test]
async fn a_seat_carried_from_its_own_hold_is_kept_as_left_for_where_it_started_later() {
    const QUEST: &str = "QEST-20261115-HARBOR";
    let dir = tempfile::tempdir().expect("a temporary folder");
    began(dir.path(), 2);
    let seat = "01a30000-0000-7000-8000-000000000e98";
    let store = Memory::default();
    let held = dir.path().join("held");
    let mut let_go = LetGo::default();
    said_in(&store, &held, "5e551088", seat, &mut let_go);
    let mut skiff = started(dir.path(), &store);
    skiff.carries = dir.path().join("carries.jsonl");
    let scratch = dir.path().join("scratch");
    skiff.scratch = Some(scratch.clone());
    let handover = through::handover(&scratch, QUEST, &skiff.hostname);
    fs::create_dir_all(&handover).expect("the handover");
    let ordered = jiff::Timestamp::now() - jiff::SignedDuration::from_mins(10);
    let carry = json!({"at": ordered.to_string(), "by": "person", "session": seat,
                       "address": "0E98", "quest": QUEST, "from": "skiff", "to": "kestrel"});
    ordered::keep(&skiff.carries, &carry).expect("the carry is kept");
    looks(&skiff);
    over(dir.path(), &store, "5e551088", seat);
    looks(&skiff);
    let line = || {
        let kept = fs::read_to_string(dir.path().join("ends-work.jsonl")).expect("the file");
        (kept.lines())
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|line| line["session"] == seat)
            .unwrap_or_else(|| panic!("the seat is kept: {kept}"))
    };
    let kept = line();
    assert_eq!(
        (
            kept["until"].is_string(),
            &kept["to"],
            kept["why"].is_null()
        ),
        (true, &Value::Null, true),
        "as having left, for no machine yet: {kept}"
    );
    fs::write(
        handover.join(format!("{seat}.started")),
        format!("{seat}\nkestrel\nabc\n"),
    )
    .expect("a mark");
    looks(&skiff);
    let kept = line();
    assert_eq!(
        (&kept["to"], kept["why"].is_null()),
        (&json!("kestrel"), true),
        "for kestrel, once its start there is marked: {kept}"
    );
    assert!(ended(&skiff).is_empty(), "and no end is told of it");
}
