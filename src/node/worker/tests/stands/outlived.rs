//! A hold that outlives the session it was for, through the worker
//! socket as a room's node serves it: the end of such a hold is no
//! word of a session later than the node last saw that session stand
//! in its seat, so one that left and whose hold ended long after is
//! kept as having left, by a node that saw it stand and by one
//! started since; and one that stood on past its leaving is ended by
//! its hold's end all the same.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::leases::gone;
use super::seated::{line_of, minted, room_keeping, says};
use crate::node::Shared;
use crate::node::tests::P4242;
use crate::store::Store;
use crate::store::memory::Memory;

/// The hold this process is below, as the worker's stand-in lays it.
const HOLD: &str = "5e551011";

fn mins(minutes: i64) -> jiff::SignedDuration {
    jiff::SignedDuration::from_mins(minutes)
}

/// The time `ago` before now.
fn back(ago: jiff::SignedDuration) -> jiff::Timestamp {
    jiff::Timestamp::now() - ago
}

/// Has `room` read its sessions and look at them, as it does each
/// minute, as its clock read `ago` before now.
fn looked(room: &Shared<Memory>, ago: jiff::SignedDuration) {
    room.read_sessions();
    let sessions = room.lock().state.sessions();
    room.note_ends(&sessions, back(ago));
}

/// Keeps, in `room`, a carry of `session` to kestrel ordered `ago`
/// before now.
fn carried(room: &Shared<Memory>, session: &str, ago: jiff::SignedDuration) {
    let carry = json!({"at": back(ago).to_string(), "by": "person", "session": session,
                       "address": "0E98", "quest": "QEST-20261115-HARBOR", "from": "skiff",
                       "to": "kestrel"});
    crate::carry::ordered::keep(&room.carries, &carry).expect("the carry is kept");
}

/// Ends the hold of `room` as its holder does, `ago` before now: its
/// record goes and how it ended is kept.
fn over(room: &Shared<Memory>, ago: jiff::SignedDuration) {
    fs::remove_file(room.held.join(format!("{HOLD}.json"))).expect("its record goes");
    let outcome = json!({"id": HOLD, "command": ["pi"], "since": "2026-11-28T06:00:00Z",
                         "at": back(ago).to_string(), "code": 0, "asked": true});
    fs::write(room.held.join(format!("{HOLD}.ended")), outcome.to_string()).expect("kept");
}

/// The line the file of seats in `dir` keeps of `session`, if any.
fn seat_of(dir: &Path, session: &str) -> Option<Value> {
    let kept = fs::read_to_string(dir.join("seats-work.jsonl")).ok()?;
    (kept.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["session"] == session)
}

/// Whether `kept`, a line of the ends, says its session left.
fn left(kept: Option<&Value>) -> bool {
    kept.is_some_and(|kept| kept["until"].is_string() && kept["why"].is_null())
}

// Our round on the marked holds (000016 F16), and HBZALA's word that
// it is the wrong end still on main (323d7b21): a hold's end was
// read as its seat saying something here then. A seat carried away
// whose hold lived on past the hour its carry is taken for, as one
// whose holder waits, was kept as having left until that hold ended,
// and then noted ended, while it ran where it went.
#[tokio::test]
async fn a_hold_that_outlives_its_seats_leaving_ends_no_seat_kept_as_having_left() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let seat = minted(mins(181), 21);
    let (room, file) = room_keeping(dir.path(), Some(P4242), &[]);
    looked(&room, mins(182));
    tokio::task::spawn_blocking(move || {
        let present = says(&room, &seat);
        looked(&room, mins(180));
        // Its program ends in its seat, carried on, and the hold lives.
        carried(&room, &seat, mins(150));
        let said = (room.store.presences().into_iter())
            .find(|kept| kept.session == seat)
            .expect("its presence");
        room.store.start_here(&seat, (*said.body).clone(), false);
        looked(&room, mins(140));
        assert!(left(line_of(&file, &seat).as_ref()), "it left");
        // The hold ends two hours on, its presence goes with it,
        // and what said it left is cleared away.
        over(&room, mins(10));
        drop(present);
        gone(&room.store, &seat);
        fs::remove_file(&room.carries).expect("its carry is cleared away");
        looked(&room, mins(0));
        let kept = line_of(&file, &seat);
        assert!(left(kept.as_ref()), "it is kept as having left: {kept:?}");
    })
    .await
    .expect("the worker's side ran");
}

// The same, where no look saw it gone while its hold lived: the
// node last saw it stand before its carry was ordered, and the hold
// that was its seat ended hours after.
#[tokio::test]
async fn a_hold_that_ends_long_after_its_seat_last_stood_is_asked_of_that_seats_leaving() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let seat = minted(mins(181), 22);
    let (room, file) = room_keeping(dir.path(), Some(P4242), &[]);
    looked(&room, mins(182));
    tokio::task::spawn_blocking(move || {
        let present = says(&room, &seat);
        looked(&room, mins(180));
        carried(&room, &seat, mins(150));
        over(&room, mins(10));
        drop(present);
        gone(&room.store, &seat);
        looked(&room, mins(0));
        let kept = line_of(&file, &seat);
        assert!(left(kept.as_ref()), "it is kept as having left: {kept:?}");
    })
    .await
    .expect("the worker's side ran");
}

// When a seat last stood is kept past the node's life once it is
// seen to stand no more, and a node started after reads it: of a
// seat kept before any node kept that, when it was taken as the
// hold's. Neither node saw either stand since.
#[tokio::test]
async fn a_node_started_since_knows_when_a_seat_last_stood_as_the_one_before_kept_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (stood, taken) = (minted(mins(400), 23), minted(mins(400), 24));
    let seats = [
        json!({"session": stood, "hold": HOLD, "since": back(mins(390)).to_string(),
               "seen": back(mins(390)).to_string(), "stood": back(mins(180)).to_string()}),
        json!({"session": taken, "hold": HOLD, "since": back(mins(180)).to_string(),
               "seen": back(mins(180)).to_string()}),
    ];
    let laid: Vec<String> = seats.iter().map(Value::to_string).collect();
    fs::write(dir.path().join("seats-work.jsonl"), laid.join("\n") + "\n").expect("laid");
    let (room, file) = room_keeping(dir.path(), Some(P4242), &[]);
    for session in [&stood, &taken] {
        carried(&room, session, mins(150));
    }
    over(&room, mins(10));
    looked(&room, mins(0));
    for session in [&stood, &taken] {
        let kept = line_of(&file, session);
        assert!(left(kept.as_ref()), "{session} left: {kept:?}");
    }
}

// What the node started after reads is written as a seat is first
// seen to stand no more, not at each look it stands.
#[tokio::test]
async fn when_a_seat_last_stood_is_kept_once_it_stands_no_more() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let seat = minted(mins(181), 25);
    let (room, _file) = room_keeping(dir.path(), Some(P4242), &[]);
    looked(&room, mins(182));
    let folder = dir.path().to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _present = says(&room, &seat);
        looked(&room, mins(180));
        let last = back(mins(170));
        room.read_sessions();
        let sessions = room.lock().state.sessions();
        room.note_ends(&sessions, last);
        let said = (room.store.presences().into_iter())
            .find(|kept| kept.session == seat)
            .expect("its presence");
        room.store.start_here(&seat, (*said.body).clone(), false);
        looked(&room, mins(160));
        looked(&room, mins(159));
        let kept = seat_of(&folder, &seat).expect("its seat is kept");
        let stood = kept["stood"].as_str().and_then(|at| at.parse().ok());
        assert_eq!(stood, Some(last), "when it last stood: {kept}");
    })
    .await
    .expect("the worker's side ran");
}

// A seat that stood on past the hour its carry is taken for never
// left by it: its hold's end is its end, as it was.
#[tokio::test]
async fn a_seat_that_stood_on_past_its_carrys_hour_is_ended_by_its_holds_end() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let seat = minted(mins(241), 26);
    let (room, file) = room_keeping(dir.path(), Some(P4242), &[]);
    looked(&room, mins(242));
    tokio::task::spawn_blocking(move || {
        let present = says(&room, &seat);
        looked(&room, mins(240));
        carried(&room, &seat, mins(180));
        looked(&room, mins(20));
        over(&room, mins(10));
        drop(present);
        gone(&room.store, &seat);
        looked(&room, mins(0));
        let kept = line_of(&file, &seat).expect("it is kept");
        assert_eq!(kept["why"], json!("ended"), "as ended: {kept}");
    })
    .await
    .expect("the worker's side ran");
}

// One that stood until its hold ended, with nothing saying it left,
// is ended as that hold ended, by when the holder says it did.
#[tokio::test]
async fn a_seat_with_no_word_of_leaving_is_ended_as_its_hold_ended() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let seat = minted(mins(31), 27);
    let (room, file) = room_keeping(dir.path(), Some(P4242), &[]);
    looked(&room, mins(32));
    tokio::task::spawn_blocking(move || {
        let present = says(&room, &seat);
        looked(&room, mins(30));
        over(&room, mins(10));
        let ended = fs::read_to_string(room.held.join(format!("{HOLD}.ended"))).expect("kept");
        let ended: Value = serde_json::from_str(&ended).expect("an outcome");
        drop(present);
        gone(&room.store, &seat);
        looked(&room, mins(0));
        let kept = line_of(&file, &seat).expect("it is kept");
        assert_eq!(
            (&kept["why"], &kept["at"]),
            (&json!("ended"), &ended["at"]),
            "as ended when its hold was: {kept}"
        );
    })
    .await
    .expect("the worker's side ran");
}
