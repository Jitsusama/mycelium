//! A read of the realm asked by a process the node can't tell from
//! one that took its asker's number since. A module of `../reads.rs`
//! that shares its helpers.
//!
//! Where the node reads when a process began, it is refused in
//! fixed words that say nothing read of the hold that number names
//! now, whatever that hold would be refused for. The row the seat
//! that reads for the machines' safety ranked on our own review of
//! the cells' read (10 December 2026): the refusal said what was
//! read of the number's hold, its id and the node's word of its
//! fence among it, before the asker's start was read again.
//!
//! On a node that reads no process's start, as a Mac's, the number
//! is all the node has of who asks. What it reads of the number's
//! hold is said first, and a hold that would else read the realm is
//! refused as such a process, so no hold reads the realm there.
//! Pinned as it stands, since no case ran a read of the realm where
//! no start is read (our own review of a cure of what a taken number
//! is told, 11 December 2026).
//!
//! Not run here, on a node that reads starts: a number taken while
//! the node reads the hold, which the start's being read once the
//! hold is answers and no case holds; a process below more than one
//! hold; the latest messages' ask and a watch; and what the node's
//! log says. On a node that reads no start: any ask but for the
//! sessions; a hold the node said no fence of, one beside the node's
//! own account, and a folder of holds others may change, each
//! refused by what is read of it as a strict one is.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::super::super::Shared;
use super::{Client, client_of, refused, room, room_below, started};
use crate::node::asker::Processes;
use crate::store::memory::Memory;

/// What such a read is refused with, whole.
const TAKEN: &str = "the process that asked can't be told from one that took its number since, \
                     so it reads its own machine's cells alone";

/// Each kind of room whose asker is refused the realm for what is
/// read of its hold, as the words that tell that refusal from the
/// others', with the folder the room stands in.
fn rooms_refused_for_their_hold() -> Vec<(&'static str, tempfile::TempDir, Shared<Memory>)> {
    let made = |said: Option<&str>, program: Option<u32>| {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let room = room_below(dir.path(), said, program);
        (dir, room)
    };
    let below = Some(crate::node::tests::P4242);
    let (strict_in, strict) = made(Some("\"strict\""), below);
    let (unsaid_in, unsaid) = made(None, below);
    let (beside_in, mut beside) = made(Some("\"fence\""), below);
    beside.starts_apart = false;
    let (open_in, open) = made(Some("\"fence\""), below);
    fs::set_permissions(
        open_in.path().join("held"),
        fs::Permissions::from_mode(0o777),
    )
    .expect("the folder of holds is opened");
    let (nowhere_in, nowhere) = made(Some("\"fence\""), None);
    vec![
        ("5e551011 runs in the strict fence", strict_in, strict),
        (
            "this node said no fence it started 5e551011 in",
            unsaid_in,
            unsaid,
        ),
        (
            "which may write what says 5e551011's fence",
            beside_in,
            beside,
        ),
        (
            "what says 5e551011's fence here can't be read as this node's word alone",
            open_in,
            open,
        ),
        ("this process runs in no hold here", nowhere_in, nowhere),
    ]
}

/// Each first line through which a read of the realm is judged, but
/// for the latest messages'.
fn asks() -> Vec<Value> {
    vec![
        json!("Sessions"),
        json!("Machines"),
        json!("HereMark"),
        json!("Builders"),
        json!({"Place": {"needs": []}}),
        json!({"Stood": {"machine": "skiff"}}),
        json!({"Hyphae": {"quest": "QEST-20261120-BOTH01"}}),
        json!({"id": 1, "ask": "hello"}),
    ]
}

/// What `room` answers each of `asks`, each on a connection of its
/// own, with `between` run once the node has read who connected on
/// every one and before any ask is sent.
async fn asked_after(
    room: &Shared<Memory>,
    asks: Vec<Value>,
    between: impl FnOnce(),
) -> Vec<(Value, Value)> {
    let clients: Vec<Client> = asks.iter().map(|_| client_of(room)).collect();
    // The node has read who connected once each connection's task
    // waits on a line, which one yield on this runtime's one thread
    // runs each to. Were that to change, the node would read the
    // start `between` lays as the asker's own and refuse as the
    // controls below are refused, failing the case.
    tokio::task::yield_now().await;
    between();
    tokio::task::spawn_blocking(move || {
        let answered = |(ask, mut client): (Value, Client)| {
            let answer = client.ask(&ask);
            (ask, answer)
        };
        asks.into_iter().zip(clients).map(answered).collect()
    })
    .await
    .expect("the readers' run")
}

/// Why `answer` refuses, as a line of the worker socket or of the
/// daemon interface says it.
fn why(answer: &Value) -> Option<&str> {
    answer["Err"]
        .as_str()
        .or_else(|| answer["error"]["message"].as_str())
}

/// That `room` refuses the sessions to an asker it has read the
/// start of, and reads the same start of still, for what it read of
/// the hold: in words holding `kind`.
async fn refuses_its_own_asker_for_its_hold(room: &Shared<Memory>, kind: &str) {
    let same = asked_after(room, vec![json!("Sessions")], || ()).await;
    assert!(
        same.iter()
            .all(|(_, answer)| why(answer).is_some_and(|why| why.contains(kind))),
        "the control: an asker told from every other is refused in words holding {kind:?}: \
         {same:?}"
    );
}

#[tokio::test]
async fn a_realm_read_by_a_process_of_another_start_is_told_nothing_read_of_its_numbers_hold() {
    for (kind, dir, room) in rooms_refused_for_their_hold() {
        refuses_its_own_asker_for_its_hold(&room, kind).await;

        let taken = asked_after(&room, asks(), || started(dir.path(), 501)).await;

        for (ask, answer) in &taken {
            assert_eq!(
                why(answer),
                Some(TAKEN),
                "{kind}, asked {ask}: another process by then is refused in the fixed words \
                 alone: {answer}"
            );
        }
    }
}

#[tokio::test]
async fn a_realm_read_by_a_process_of_no_start_read_is_told_nothing_read_of_its_numbers_hold() {
    for (kind, dir, room) in rooms_refused_for_their_hold() {
        refuses_its_own_asker_for_its_hold(&room, kind).await;
        let stat = (dir.path().join("proc"))
            .join(std::process::id().to_string())
            .join("stat");
        fs::remove_file(stat).expect("its start is unsaid");

        let unread = asked_after(&room, asks(), || ()).await;

        for (ask, answer) in &unread {
            assert_eq!(
                why(answer),
                Some(TAKEN),
                "{kind}, asked {ask}: one of no start read is refused in the fixed words \
                 alone: {answer}"
            );
        }
    }
}

/// [`room`], its node reading no process's start. Its listing of
/// processes is the machine's own, which no stand-in answers for, so
/// this process is made the program of the hold 5e551011 itself.
fn room_that_reads_no_start(dir: &Path, said: &str) -> Shared<Memory> {
    let mut room = room(dir, Some(said));
    room.processes = Arc::new(Processes::Listed("/".into()));
    let record = dir.join("held").join("5e551011.json");
    let keeps = fs::read(&record).expect("the hold's record");
    let mut keeps: Value = serde_json::from_slice(&keeps).expect("a record");
    keeps["pid"] = json!(std::process::id());
    fs::write(&record, keeps.to_string()).expect("the record is written");
    room
}

#[tokio::test]
async fn where_no_start_is_read_a_strict_hold_is_refused_the_realm_by_what_is_read_of_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = room_that_reads_no_start(dir.path(), "\"strict\"");

    let why = refused(&room, json!("Sessions")).await;

    assert!(
        why.starts_with("5e551011 runs in the strict fence"),
        "what is read of the number's hold is said first: {why}"
    );
}

#[tokio::test]
async fn where_no_start_is_read_a_fenced_hold_is_refused_the_realm_as_a_number_it_cant_tell() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = room_that_reads_no_start(dir.path(), "\"fence\"");

    let why = refused(&room, json!("Sessions")).await;

    assert_eq!(
        why, TAKEN,
        "a hold that reads the realm where starts are read reads none of it here"
    );
}
