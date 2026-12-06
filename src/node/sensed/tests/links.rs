//! Whose link makes a machine a room a node answers: one the node
//! keeps in its own process, for as long as it keeps it and whoever
//! carries the node's asks of the machine meanwhile, and no link
//! another process carries to the node.

use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, BufReader, DuplexStream, Lines};
use tokio::task::JoinHandle;

use super::rooms::{asked_by_its_link, asks_as, opening, told_to};
use super::*;
use crate::link::carried::{Carries, to_link};
use crate::node::Processes;
use crate::node::tests::{holding_skiff, linked_to_one_answering, reaching_basin};

/// How long a test waits on what should come at once.
const PATIENCE: Duration = Duration::from_secs(30);

/// Why a node refuses a machine no link of its own reaches.
const NO_LINK: &str = "keeps no link in its own process to the machine";

/// A link another process carries to `shared`'s node, reaching
/// `machine`, as any client of the node's socket that says `Carry`
/// makes one, once the node's asks of `machine` go through it: the
/// client's end, which hangs up as it is dropped, and the carrying,
/// which ends then.
async fn carried_to(
    shared: &Shared<Memory>,
    machine: &'static str,
) -> (Lines<BufReader<DuplexStream>>, JoinHandle<()>) {
    let (node_end, client_end) = tokio::io::duplex(4096);
    let (reading, writing) = tokio::io::split(node_end);
    let asks = shared.asks.clone();
    let carrying = tokio::spawn(async move {
        let taking = |_| Err("this node takes nothing handed".to_owned());
        let lines = BufReader::new(reading).lines();
        to_link(&asks, (machine, Carries::of([])), lines, writing, taking).await;
    });
    let mut client = BufReader::new(client_end).lines();
    let said = tokio::time::timeout(PATIENCE, client.next_line()).await;
    let said = said.expect("the node answers the carry in time");
    let said = said.expect("its answer is read").expect("a line");
    assert!(said.contains("Carrying"), "the node carries it: {said}");
    (client, carrying)
}

#[tokio::test]
async fn a_room_only_a_link_another_process_carries_reaches_is_told_and_kept_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    let _carried = carried_to(&shared, "gannet").await;
    assert!(
        shared.asks.there("gannet").is_some(),
        "the node's asks of gannet go through the link carried to it"
    );

    let told = asks_as(&shared, "gannet", "changes", &[TERN], 0);

    let why = told.expect_err(
        "any client of the node's socket may say it carries a link to a machine, so only \
         a link the node keeps itself makes that machine a room it answers",
    );
    assert!(
        why.contains(NO_LINK) && !why.contains("gannet"),
        "it is refused as a machine no link of the node's own reaches, with no name back: {why}"
    );
    assert_eq!(
        found(&shared.sensing.tray, &[line(12, json!({"draft": "no"}))], 2).unwanted,
        1,
        "and nothing it named is kept"
    );
}

#[tokio::test]
async fn a_room_whose_own_link_went_is_refused_though_a_carried_link_reaches_it() {
    let dir = tempfile::tempdir().expect("a folder");
    let shared = asked_by_its_link(dir.path());
    told_to(&shared, "wren", &[TERN], 0);
    // The link standing in for the node's own goes as another takes
    // its place in the node's asks of wren.
    let _carried = carried_to(&shared, "wren").await;

    let refused = tokio::time::timeout(PATIENCE, async {
        loop {
            if let Err(why) = asks_as(&shared, "wren", "changes", &[TERN], 0) {
                break why;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;

    let why = refused.expect(
        "a room is answered only while a link the node keeps reaches it, so once that \
         link went wren is refused, though a carried link still reaches it",
    );
    assert!(
        why.contains(NO_LINK),
        "as a machine no link of its own reaches: {why}"
    );
}

#[tokio::test]
async fn a_room_stays_answered_though_a_client_took_its_links_asks_and_hung_up() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path();
    let store = Memory::default();
    let processes = Processes::Folder("/nowhere/proc".into());
    let mut skiff = holding_skiff(folder, store.clone(), None, processes);
    skiff.client = i32::try_from(std::process::id()).ok();
    let table = json!({"open": [TERN]});
    skiff.sensing.tray.opened(&opening(folder, &table));
    // A link skiff's node keeps in its own process, as it dials one.
    let wren = reaching_basin("wren", false, true);
    linked_to_one_answering((&skiff, &store), folder, wren, Vec::new()).await;
    told_to(&skiff, "wren", &[TERN], 0);

    let (client, carrying) = carried_to(&skiff, "wren").await;
    drop(client);
    let ended = tokio::time::timeout(PATIENCE, carrying).await;
    ended
        .expect("the carrying ends in time")
        .expect("as its client hangs up");

    let told = asks_as(&skiff, "wren", "changes", &[TERN], 0);
    assert!(
        matches!(told, Ok(Response::RoomSensed { .. })),
        "the node's own link to wren stands, so wren is answered though a client of the \
         node's socket took the node's asks of wren and hung up: {told:?}"
    );
}
