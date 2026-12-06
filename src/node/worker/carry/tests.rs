//! A carry a room's session asks of itself through the worker socket:
//! told, kept and carried on to a room beside its own alone, with no
//! session lost whatever that room answers.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::super::super::tests::{P4242, alone_with, listed_as};
use super::super::super::{ForWhom, carried_starts_nowhere};
use super::super::sprout::tests::beside::skiff_beside_rooms;
use super::super::tests::{Client, presence, worker_within};
use super::*;
use crate::carry::through;
use crate::store::memory::Memory;
use crate::wire::Start;

/// How long a test waits on the node before failing.
const PATIENCE: Duration = Duration::from_secs(30);

/// The quest the room's session works on, as its presence says.
const QUEST: &str = "QEST-20261106-KP0L6A";

/// Why the seat goes.
const WHY: &str = "skiff is short of memory";

/// What a room that takes no carry is told, word for word.
const NOWHERE: &str = "tern is a room or a worker, where a carried session doesn't start yet, \
                       so nothing is carried there and each session stays where it runs; start \
                       a new session there instead";

/// Stops what the room carries on in the background once its test
/// ends, however it ends, so no carry waits out its hour.
struct Stops(Arc<AtomicBool>);

impl Drop for Stops {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Skiff as [`skiff_beside_rooms`] makes it, with what stops its
/// carries as the test ends.
fn skiff(dir: &Path) -> (Shared<Memory>, Stops) {
    let (mut room, _given, _book) = skiff_beside_rooms(dir);
    // Its handover is read where it shares, as a node started with
    // its shares reads it.
    room.scratch = room.shares.as_ref().map(|places| places.scratch.clone());
    room.carries = dir.join("carries.jsonl");
    // Its link with tern has stood since it began, so tern is in
    // reach, and is a worker's, as a room's link with a room is.
    let now = jiff::Timestamp::now().as_millisecond();
    room.store.mark_linked("tern", now).expect("standing");
    room.store.mark_worker("tern", true);
    // The quest is here, as the machine that made the room gave it.
    let quest = room.shares.as_ref().expect("it shares").record(QUEST);
    fs::create_dir_all(&quest).expect("the quest's record");
    fs::write(quest.join("README.md"), "# A quest\n").expect("its README");
    let stops = Stops(Arc::clone(&room.stopped));
    (room, stops)
}

/// Asks `room` a carry to `to` for `why` as this process, as the
/// worker socket reads one: the room it answers, or why it refuses.
async fn asks_for(room: &Shared<Memory>, to: &str, why: &str) -> Result<String, String> {
    let asked: Carrying =
        serde_json::from_value(json!({"to": to, "why": why})).expect("a carry as it is read");
    let pid = i32::try_from(std::process::id()).expect("a process id");
    let client = (pid, crate::node::started_at(Some(pid), &room.processes));
    asking(room, client, asked).await
}

/// Asks `room` a carry to `to` as this process.
async fn asks(room: &Shared<Memory>, to: &str) -> Result<String, String> {
    asks_for(room, to, WHY).await
}

/// Each carry `room` keeps, oldest first.
fn kept_by(room: &Shared<Memory>) -> Vec<Value> {
    let kept = fs::read_to_string(&room.carries).unwrap_or_default();
    kept.lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect()
}

/// Each steer waiting in `room`'s inbox for `address`.
fn told(room: &Shared<Memory>, address: &str) -> Vec<Value> {
    let Ok(inbox) = fs::read_dir(room.steers.join(address)) else {
        return Vec::new();
    };
    inbox
        .flatten()
        .map(|file| serde_json::from_slice(&fs::read(file.path()).expect("a steer")).expect("JSON"))
        .collect()
}

/// What `room` said in its log since `before` lines were said.
fn said_since(before: usize) -> Vec<String> {
    crate::lines::said().split_off(before)
}

/// The handover the quest's sessions on `room` leave through.
fn handover(room: &Shared<Memory>) -> PathBuf {
    let host = rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned();
    let places = room.shares.as_deref().expect("it shares");
    through::handover(&places.scratch, QUEST, &host)
}

/// The seat leaves `room` on its carry as its harness has it leave:
/// its hold parked, its done file written last, and its presence
/// ended.
fn leaves(room: &Shared<Memory>) {
    let record = room.held.join("5e551011.json");
    let mut hold: crate::hold::Held =
        serde_json::from_slice(&fs::read(&record).expect("its record")).expect("a record");
    (hold.parked, hold.pid) = (true, 0);
    fs::write(&record, serde_json::to_vec(&hold).expect("a record")).expect("it is parked");
    let handover = handover(room);
    fs::create_dir_all(&handover).expect("its handover");
    let done = handover.join("01a1.done.json");
    // A moment on, so it reads as written since the carry just kept,
    // whatever the folder's clock rounds a change to.
    std::thread::sleep(Duration::from_millis(30));
    fs::write(&done, json!({"session": "01a1"}).to_string()).expect("its done file");
    room.store.start_here("01a1", seated(), false);
    room.read_sessions();
}

/// Waits until `come` holds, looking every while, or fails saying
/// `what` never came.
async fn comes(what: &str, mut come: impl FnMut() -> bool) {
    let waited = tokio::time::timeout(PATIENCE, async {
        while !come() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    assert!(waited.await.is_ok(), "{what}");
}

/// Each start `starts` holds, as its room was asked it.
fn asked_of(starts: &Mutex<Vec<Start>>) -> Vec<Start> {
    starts.lock().expect("what the room was asked").clone()
}

/// The seat's session as it leaves: what its done file says of it.
fn gone() -> Done {
    Done {
        session: "01a1".to_owned(),
        started_before: None,
    }
}

/// The seat's presence as it stands in its hold.
fn seated() -> Value {
    let mut own = presence("01a1", "4UHC5Q");
    own["owner"] = json!({"pid": P4242});
    own
}

/// The name the seat's start on tern is asked under: this node's own,
/// of the name any carry of that session there for that quest has,
/// as the seat's asker has it. The same from every build.
const NAMED: &str = "skiff-c85cc8ff5011d5d0";

/// Waits until the carry `room` carries on for the seat's hold has
/// ended here, its lines said on a thread no test reads.
async fn carried_on(room: &Shared<Memory>) {
    let hold = (room.held.clone(), "5e551011".to_owned());
    comes("the carry carried on here ends", || {
        !going().contains(&hold)
    })
    .await;
}

/// What the seat's hold is told while a carry of it goes to tern.
const GOING_TO_TERN: &str = "5e551011 has a carry going to tern already, so it asks no other \
                             until that one has arrived, come back or been refused";

/// What the log says of a seat's hold let go once tern holds it.
const LET_GO: &str = "4UHC5Q, carried to tern and held there, left its hold here, 5e551011, \
                      parked: it is let go";

/// Whether `room`'s log said `line` since `before` lines were said.
fn says(before: usize, line: &str) -> bool {
    said_since(before).iter().any(|said| said == line)
}

// Joel, 5 December 2026 (b4b38cff): "a mycelial network that is self
// supporting and growing". A room ran a command for the room beside
// it and sprouted a lane there, and no seat could move itself: a
// room's session has no node socket, its worker socket took no carry,
// and main carries nothing to any room. KP0L6A 97444cc9: the worker
// socket takes a seat's carry of itself to a room beside, told and
// kept as any session's own carry is, and (i) the person's carry and
// another agent's to the same room stay refused word for word.
#[tokio::test]
async fn a_seat_carries_itself_to_a_room_beside_its_own_and_no_other_carry_goes_there() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    let kestrel = room.asks.starting_as("kestrel", "0f0f0f0f");
    let before = crate::lines::said().len();
    assert_eq!(
        asks(&room, "tern").await,
        Ok("tern".to_owned()),
        "it is answered the room it was told to carry to"
    );
    assert_eq!(
        told(&room, "4UHC5Q"),
        [json!({"act": "ordered-carry", "to": "tern", "why": WHY,
                "by": "4UHC5Q", "from": "4UHC5Q"})],
        "its session is told to carry, as carried by itself"
    );
    let kept = kept_by(&room);
    let [line] = kept.as_slice() else {
        panic!("one carry is kept: {kept:?}");
    };
    assert_eq!(
        json!({
            "by": line["by"], "asker": line["asker"], "itself": line["itself"],
            "session": line["session"], "address": line["address"], "quest": line["quest"],
            "from": line["from"], "to": line["to"], "why": line["why"],
            "held": line["held"], "beside": line["beside"],
        }),
        json!({
            "by": "4UHC5Q", "asker": "01a1", "itself": true, "session": "01a1",
            "address": "4UHC5Q", "quest": QUEST, "from": "skiff", "to": "tern", "why": WHY,
            "held": "5e551011", "beside": true,
        }),
        "kept as its own carry, with the hold the kernel named and that a seat asked it"
    );
    let asks_it = format!("4UHC5Q in 5e551011 asks a carry to tern for {QUEST}");
    assert!(
        said_since(before).contains(&asks_it),
        "the log says who asked, where and for which quest"
    );
    assert!(
        asked_of(&tern).is_empty() && asked_of(&kestrel).is_empty(),
        "no machine is asked anything while its session still runs here"
    );
    // The person's carry and another agent's to that room, as main
    // refuses each: the arrival's start, and the carry itself, which
    // reads the room as ground no carry starts on. A room's node
    // can't prove the fence of a session of another account, so it
    // refuses the carry before that.
    let sessions = room.lock().state.sessions();
    let target = room.alone_here(&sessions, "4UHC5Q").expect("it stands");
    let said = json!({"act": "ordered-carry", "to": "tern", "why": WHY});
    let there = (room.as_carried(room.others()).into_iter())
        .find(|machine| machine.name == "tern")
        .expect("tern is known");
    assert!(
        room.starts_nowhere("tern", &there),
        "no other carry reads that room as ground a session starts on"
    );
    for for_whom in [ForWhom::AnAgent(Some(Kind::Fence)), ForWhom::Itself] {
        let carried = room
            .carry_from_here(target, "4UHC5Q", &said, ("WCJQSG", for_whom), json!({}))
            .await;
        assert!(
            carried.is_err() && kept_by(&room).len() == 1,
            "no other carry goes there, and none is kept: {carried:?}"
        );
    }
    let arrival = crate::carry::arriving(QUEST, "skiff", "tern", &gone(), None);
    assert_eq!(
        (
            room.arrives_where_lent(&[arrival]),
            carried_starts_nowhere("tern")
        ),
        (Some(NOWHERE.to_owned()), NOWHERE.to_owned()),
        "nor the arrival the person's carry would start there"
    );
    assert_eq!(kept_by(&room).len(), 1, "and none of them is kept");
}

// KP0L6A 97444cc9 (e): a seat names a room beside its own as a sprout
// or a run may, and nothing else: not its own machine, not the one
// that made it, no machine a person works at and none out of reach.
// (i): a room that reaches what only a lent machine reaches is still
// refused as every carry there is.
#[tokio::test]
async fn a_seats_carry_names_a_room_beside_this_one_and_no_other_machine() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    let kestrel = room.asks.starting_as("kestrel", "0f0f0f0f");
    for (machine, lacks) in [
        ("skiff", "it is this machine"),
        (
            "kestrel",
            "it made skiff, whose home it is and no room beside it",
        ),
        (
            "osprey",
            "its record doesn't declare it a worker, as one lent or paid for is declared",
        ),
        ("gull", "this node keeps no record of such a machine"),
        ("wren", "no link here reaches it now"),
    ] {
        assert_eq!(
            asks(&room, machine).await,
            Err(format!(
                "{machine:?} is no room beside skiff that a carry here may name, since \
                 {lacks}, so 5e551011 carries nothing there: it could be tern"
            )),
        );
    }
    let mut reaching = room
        .store
        .machines()
        .into_iter()
        .find(|one| one.name == "tern")
        .expect("tern's record");
    let declared = reaching.declared.as_mut().expect("it declares");
    declared.reach.push("aquifer".to_owned());
    room.store
        .put_machine(&reaching)
        .expect("its record is kept");
    assert_eq!(
        asks(&room, "tern").await,
        Err(NOWHERE.to_owned()),
        "a room reaching what only a lent machine reaches takes no seat's carry either"
    );
    // A machine that keeps none as having made it is no room.
    let mut unshared = room.clone();
    unshared.shares = None;
    fs::remove_file(dir.path().join("state").join("made-by")).expect("its maker's record goes");
    for unmade in [&room, &unshared] {
        assert_eq!(
            asks(unmade, "tern").await,
            Err(
                "skiff keeps no machine as having made it, so it is no room and none stands \
                 beside it: 5e551011 asks no carry"
                    .to_owned()
            ),
            "whether its record names none or it shares nothing to keep one in"
        );
    }
    assert!(
        asked_of(&tern).is_empty() && asked_of(&kestrel).is_empty(),
        "no machine is asked a start by any of them"
    );
    assert!(
        kept_by(&room).is_empty() && told(&room, "4UHC5Q").is_empty(),
        "nothing is kept and its session is told nothing"
    );
}

// KP0L6A 97444cc9 (a), (c), (d): who is carried is the one session the
// node's own listing places in the asker's hold, for the quest its
// presence says, never what the ask says; and a carry says why.
#[tokio::test]
async fn a_seats_carry_is_of_the_one_session_in_its_hold_that_says_a_quest_and_says_why() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    assert_eq!(
        asks_for(&room, "tern", " \t").await,
        Err("a carry says why, and a blank reason says nothing".to_owned())
    );
    assert_eq!(
        asks_for(&room, "tern", &"y".repeat(1025)).await,
        Err("a carry's reason may be 1024 bytes at most, so nothing was asked".to_owned())
    );
    let owned = |session: &str, address: &str| {
        let mut own = presence(session, address);
        own["owner"] = json!({"pid": P4242});
        own
    };
    let mut questless = seated();
    questless
        .as_object_mut()
        .expect("a presence")
        .remove("quest");
    room.store.start_here("01a1", questless, true);
    room.read_sessions();
    assert_eq!(
        asks(&room, "tern").await,
        Err(
            "4UHC5Q in 5e551011 says no quest it works on, and a room beside skiff takes \
             only a quest the room asking was given, so it isn't carried"
                .to_owned()
        )
    );
    let mut unfit = seated();
    unfit["quest"] = json!("../QEST-20261106-KP0L6A");
    room.store.start_here("01a1", unfit, true);
    room.read_sessions();
    assert_eq!(
        asks(&room, "tern").await,
        Err(
            "4UHC5Q in 5e551011 says it works on what is no quest's id, so it isn't carried"
                .to_owned()
        )
    );
    room.store.start_here("01a1", owned("01a1", "4UHC5Q"), true);
    room.store.start_here("01a2", owned("01a2", "9XKQ2P"), true);
    room.read_sessions();
    assert_eq!(
        asks(&room, "tern").await,
        Err(
            "more than one session is listed in 5e551011, so whose carry it is can't be told"
                .to_owned()
        )
    );
    room.store
        .start_here("01a1", owned("01a1", "4UHC5Q"), false);
    room.store
        .start_here("01a2", owned("01a2", "9XKQ2P"), false);
    room.read_sessions();
    assert_eq!(
        asks(&room, "tern").await,
        Err("no session is listed in 5e551011, so no cell is there to carry".to_owned())
    );
    assert!(
        asked_of(&tern).is_empty() && kept_by(&room).is_empty(),
        "none of them is kept or asked of tern"
    );
}

// KP0L6A 97444cc9 (b): only a room's seat asks one, judged as a run's
// asker is, before any machine is named.
#[tokio::test]
async fn a_carry_is_asked_only_from_a_hold_its_rooms_node_says_it_started_looser_than_strict() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    let said = room.held.join("5e551011.fenced");
    let none = "so 5e551011 asks no carry to a room beside skiff: only a hold its node says it \
                started looser than strict asks one";
    let mut home = room.clone();
    home.starts_apart = false;
    assert_eq!(
        asks(&home, "tern").await,
        Err(format!(
            "this node's sessions run as its own account, which may write what says \
             5e551011's fence, {none}"
        )),
        "a machine whose sessions run as its node's account is no room"
    );
    fs::remove_file(&said).expect("what said its fence goes");
    assert_eq!(
        asks(&room, "tern").await,
        Err(format!(
            "this node said no fence it started 5e551011 in, {none}"
        ))
    );
    crate::hold::say_fenced(&room.held, "5e551011", Kind::Strict).expect("said strict");
    // A machine that is no room beside is asked, and nothing says so.
    assert_eq!(
        asks(&room, "gull").await,
        Err(format!(
            "this node says 5e551011 runs strictly fenced, {none}"
        )),
        "a strict hold is told nothing of the machines here"
    );
    // The kernel's word of this process, as its stand-in keeps it: a
    // child of the first process, and of no program a hold keeps.
    let own = dir.path().join("proc").join(std::process::id().to_string());
    fs::write(own.join("status"), "Name:\tpi\nPPid:\t1\n").expect("its status is written");
    assert_eq!(
        asks(&room, "tern").await,
        Err("this process runs in no hold here".to_owned())
    );
    assert!(
        asked_of(&tern).is_empty() && kept_by(&room).is_empty(),
        "none of them is kept or asked of tern"
    );
}

// KP0L6A 97444cc9 (g): one carry goes a hold at a time, by this node
// while it carries one on, and by its record of carries to a node
// started since, for as long as a node carries one on.
#[tokio::test]
async fn a_hold_has_one_carry_going_as_this_node_and_its_record_say() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    assert_eq!(asks(&room, "tern").await, Ok("tern".to_owned()));
    assert_eq!(
        asks(&room, "tern").await,
        Err(GOING_TO_TERN.to_owned()),
        "while this node carries its first on"
    );
    let kept = kept_by(&room);
    let [line] = kept.as_slice() else {
        panic!("the one carry is kept, and nothing of the second: {kept:?}");
    };
    // Another room's node, as one started since: all it has of that
    // carry is its line.
    let since = tempfile::tempdir().expect("a temporary folder");
    let (later, _stops) = skiff(since.path());
    let _tern = later.asks.starting_as("tern", "7e7e7e7e");
    fs::write(&later.carries, format!("{line}\n")).expect("its line is kept there");
    assert_eq!(
        asks(&later, "tern").await,
        Err(GOING_TO_TERN.to_owned()),
        "a carry told within the hour a node carries one on, by its record alone"
    );
    let mut old = line.clone();
    let ago = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(2);
    old["at"] = json!(ago.to_string());
    fs::write(&later.carries, format!("{old}\n")).expect("an older line is kept there");
    assert_eq!(
        asks(&later, "tern").await,
        Ok("tern".to_owned()),
        "one told longer ago, whose session never left, is waited on no more"
    );
    assert_eq!(kept_by(&later).len(), 2, "and that carry is kept");
    assert!(
        asked_of(&tern).is_empty(),
        "tern is asked nothing while its session runs here"
    );
}

// KP0L6A 97444cc9 (ii): NO SESSION LOST. The room beside refuses the
// start: the same session is woken in its own hold here, its done
// file marked started so no later carry starts it anywhere, and
// nothing asks that room again. Woken, it may ask another carry.
#[tokio::test]
async fn a_seat_the_room_beside_refuses_is_woken_in_its_own_hold_and_starts_nowhere() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    // Tern's node refuses every start asked of it.
    let tern = room.asks.running_as("tern", Vec::new());
    let record = room.held.join("5e551011.json");
    let stood = fs::read(&record).expect("its hold's record");
    assert_eq!(asks(&room, "tern").await, Ok("tern".to_owned()));
    let before = crate::lines::said().len();
    leaves(&room);
    let wake = crate::hold::wake(&room.held, "5e551011");
    comes("its hold is woken once tern refuses its start", || {
        wake.exists()
    })
    .await;
    carried_on(&room).await;
    let mark = fs::read_to_string(handover(&room).join("01a1.started")).unwrap_or_default();
    assert_eq!(
        mark.lines().take(2).collect::<Vec<_>>(),
        ["01a1", "skiff"],
        "its done file is marked started here, so no later carry starts it"
    );
    room.settle_carries();
    assert!(!says(before, LET_GO), "a look lets no hold go");
    assert!(
        tern.lock().expect("what tern ran").is_empty(),
        "and tern ran nothing"
    );
    // Even were its hold parked with no wake beside it, as a seat
    // that parks later stands, no look asks a room to start it: its
    // done file says it started.
    fs::remove_file(&wake).expect("its holder took the wake");
    let later = room.asks.starting_as("tern", "7e7e7e7e");
    room.settle_carries();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        asked_of(&later).is_empty(),
        "a look asks tern nothing more of it"
    );
    // Its holder starts its program again: the same session, in the
    // same hold.
    fs::write(&record, stood).expect("its hold runs again");
    room.store.start_here("01a1", seated(), true);
    room.read_sessions();
    let again = tokio::time::timeout(PATIENCE, async {
        loop {
            let said = asks(&room, "tern").await;
            if said.as_ref().err().map(String::as_str) != Some(GOING_TO_TERN) {
                break said;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    assert_eq!(
        again.await.expect("its first carry ends"),
        Ok("tern".to_owned()),
        "back in its hold, it may ask another carry"
    );
}

// KP0L6A 97444cc9 (ii), (iii): the room beside starts it, asked once
// under a carry's own name and in a fence no looser than its hold
// here; its hold here is kept until that room's node says it holds
// the session, then let go, on a room where a person may work.
#[tokio::test]
async fn a_seat_held_on_the_room_beside_has_its_parked_hold_here_let_go() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    assert!(
        !room.processes.is_unattended(),
        "a room no node was told nobody works at"
    );
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    assert_eq!(asks(&room, "tern").await, Ok("tern".to_owned()));
    let before = crate::lines::said().len();
    leaves(&room);
    comes("tern is asked to start it once it left", || {
        !asked_of(&tern).is_empty()
    })
    .await;
    let asked = asked_of(&tern);
    let [start] = asked.as_slice() else {
        panic!("tern is asked one start: {asked:?}");
    };
    assert!(
        start.once.as_deref() == Some(NAMED),
        "under this node's name for any carry of it there: {start:?}"
    );
    assert_eq!(
        start.work.fence.map(|fence| fence.kind),
        Some(crate::placement::FenceKind::Fence),
        "in a fence no looser than its hold here was started in: {start:?}"
    );
    assert!(!start.carries, "and never as the person's carry: {start:?}");
    room.settle_carries();
    assert!(
        !says(before, LET_GO),
        "its hold here is kept while tern's node holds no session of it"
    );
    let mut there = presence("01a1", "4UHC5Q");
    there[crate::mesh::HELD_AS] = json!("7e7e7e7e");
    room.store.start_elsewhere("01a1", "tern", there);
    room.read_sessions();
    room.settle_carries();
    assert!(
        says(before, LET_GO),
        "and let go once it does: {:?}",
        said_since(before)
    );
    assert!(
        !crate::hold::wake(&room.held, "5e551011").exists(),
        "nothing wakes it"
    );
    room.settle_carries();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(asked_of(&tern).len(), 1, "tern was asked the one start");
}

// KP0L6A 97444cc9 (ii), (a), (c), (d): the room beside never answers.
// The session is never started here again nor woken: its hold stays
// parked, its carry reads as carrying, and each look asks that room
// again from the record alone, as a node started since would, under
// the same name, so a start that landed unanswered is joined.
#[tokio::test]
async fn a_seat_the_room_beside_never_answers_stays_parked_and_is_asked_again_at_a_look() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (room, _stops) = skiff(dir.path());
    // A link to tern that goes once it took a run.
    let taken = room.asks.taking_a_run("tern");
    assert_eq!(asks(&room, "tern").await, Ok("tern".to_owned()));
    let run: crate::wire::Run =
        serde_json::from_value(json!({"work": {}, "command": ["true"]})).expect("a run");
    drop(room.asks.run("tern", run).await);
    taken.await.expect("tern's link goes with the run it took");
    let before = crate::lines::said().len();
    leaves(&room);
    carried_on(&room).await;
    let wake = crate::hold::wake(&room.held, "5e551011");
    let mark = handover(&room).join("01a1.started");
    assert!(
        !wake.exists() && !mark.exists(),
        "it is never woken on silence, nor its done file marked started"
    );
    let records = room.carry_records();
    assert!(
        records
            .values()
            .any(|record| record.to_string().contains("\"carrying\"")),
        "its carry reads as carrying: {records:?}"
    );
    // The node starts again, and tern's link is back.
    room.store.start_node_again();
    room.read_sessions();
    let tern = room.asks.starting_as("tern", "7e7e7e7e");
    comes("a look asks tern again, from the record", || {
        room.settle_carries();
        !asked_of(&tern).is_empty()
    })
    .await;
    room.settle_carries();
    tokio::time::sleep(Duration::from_millis(200)).await;
    room.settle_carries();
    let asked = asked_of(&tern);
    let [start] = asked.as_slice() else {
        panic!("tern is asked one start, however many looks follow: {asked:?}");
    };
    assert_eq!(
        start.once.as_deref(),
        Some(NAMED),
        "under the name a first ask that reached tern goes under"
    );
    assert!(
        !wake.exists() && !says(before, LET_GO),
        "still parked, and kept, until tern's node holds it"
    );
}

// The worker socket takes it as it takes a run: the first and only
// ask of a connection of its own, with a room and a reason and
// nothing else, so nothing a session adds names a session, a quest,
// a fence or a folder.
#[tokio::test]
async fn the_worker_socket_takes_a_carry_as_a_connections_first_ask_with_nothing_added() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let socket = dir.path().join("mycelium").join("work.sock");
    let worker = dir.path().join("worker").join("socket");
    let given = worker_within(dir.path(), Some(P4242));
    let (stop, node) = alone_with(&Memory::default(), &socket, given);
    let asked = worker.clone();
    let mut present = tokio::task::spawn_blocking(move || {
        let mut present = Client::connect(&asked);
        let said = present.ask(&json!({"Presence": {"presence": presence("01b2", "7WRKR1")}}));
        assert_eq!(said, json!({"Ok": "Present"}), "the session is present");
        present
    })
    .await
    .expect("the presence");
    let _ = listed_as(socket.clone(), "01b2", |one| one.held.is_some()).await;
    tokio::task::spawn_blocking(move || {
        let carry = json!({"to": "tern", "why": WHY});
        let said = Client::connect(&worker).ask(&json!({"Carry": carry}));
        let why = said["Err"].as_str().expect("a refusal");
        assert!(
            why.starts_with("this node's sessions run as its own account")
                && why.contains("so 5e551011 asks no carry to a room beside skiff"),
            "a node whose sessions run as its account takes none, by the carry's own judge: {said}"
        );
        for added in ["session", "quest", "fence", "folder", "here", "itself"] {
            let mut naming = carry.clone();
            naming[added] = json!(QUEST);
            let said = Client::connect(&worker).ask(&json!({"Carry": naming}));
            let why = said["Err"].as_str().expect("a refusal");
            assert!(
                why.starts_with("not an ask of the worker socket") && why.contains(added),
                "a carry that names its {added} is no ask at all: {said}"
            );
        }
        assert_eq!(
            present.ask(&json!({"Carry": carry})),
            json!({"Err": "a sprout, its end, a lend, a run, a carry or naming opens a \
                           connection"}),
            "and on a connection holding a presence it is refused"
        );
    })
    .await
    .expect("the asks");
    let _ = stop.send(());
    node.await.expect("the node's task").expect("the node ends");
}
