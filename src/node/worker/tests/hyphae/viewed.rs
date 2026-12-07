//! A quest's open view, read through the worker socket: by a session
//! in a hold as any read of the quests is, and by a process of the
//! worker's own account that runs in no hold, which is answered that
//! and nothing else; asked of the machine the room hangs from where it
//! hangs from one, whether or not its own index holds the quest.

use std::path::Path;

use serde_json::{Value, json};

use super::super::far::{SKIFF, asking, dialled, handed, hanging, read_of, record_of, said};
use super::super::reads::{client_of, room_below};
use super::{KESTRL, PLAN, answered, sharing, write};
use crate::node::Shared;
use crate::node::tests::P4242;
use crate::store::memory::Memory;

/// The quest each session the room's node knows says it works on.
const HELD: &str = "QEST-20261106-KP0L6A";

/// Skiff as a room that hangs from no machine, its node sharing a
/// store that holds kestrel's quest with a plan that leaves one item
/// open: the asking process below `program`, or in no hold.
fn roomed(dir: &Path, said: &str, program: Option<u32>) -> Shared<Memory> {
    let store = dir.join("quests");
    let readme = "---\nstatus: active\n---\n# Teach Kestrel to Hover\n";
    write(&store, &format!("{KESTRL}/README.md"), readme);
    write(
        &store,
        &format!("{KESTRL}/{PLAN}"),
        "- [x] lift\n- [ ] hold\n",
    );
    write(&store, &format!("{HELD}/README.md"), "# Mycelium\n");
    sharing(room_below(dir, Some(said), program), &store)
}

/// The ask for the open view of `quest`.
fn view_of(quest: &str) -> Value {
    json!({"Hyphae": {"quest": quest, "document": "open"}})
}

/// The items `answer`'s open view says the plan leaves open.
fn open_items(answer: &Value) -> Value {
    answer["Ok"]["Hypha"]["document"]["Open"]["documents"][1]["items"].clone()
}

// KP0L6A b28de784, HBZALA 50648724 (7 December): a unit or a timer of
// the worker's own account has no session to ask through, so the
// ledger of open work on a room could read no quest at all.
#[tokio::test]
async fn a_process_in_no_hold_is_answered_a_quests_open_view_and_nothing_else() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = roomed(dir.path(), "\"fence\"", None);
    let view = answered(&room, view_of(KESTRL)).await;
    assert_eq!(
        open_items(&view),
        json!([{"line": 2, "heading": null, "text": "- [ ] hold", "cut": false}]),
        "it reads what the quest leaves open: {view}"
    );
    assert_eq!(view["Ok"]["Hypha"]["record"]["id"], json!(KESTRL));
    assert_eq!(
        view["Ok"]["Hypha"]["document"]["Open"]["holders"],
        json!([]),
        "no session the node knows works on it"
    );
    // The sessions the node knows work on a quest are named with it.
    let held = answered(&room, view_of(HELD)).await;
    let holders = held["Ok"]["Hypha"]["document"]["Open"]["holders"].clone();
    let named: Vec<(&str, &str)> = (holders.as_array().into_iter().flatten())
        .filter_map(|holder| Some((holder["address"].as_str()?, holder["machine"].as_str()?)))
        .collect();
    assert_eq!(
        named,
        [("4UHC5Q", "skiff"), ("FAR001", "tern"), ("OTHER1", "skiff")],
        "each by its address and machine: {held}"
    );
    // Every other ask keeps the hold rule, and so does every name that
    // is not the view's word whole.
    let others = [
        json!({"Hyphae": {}}),
        json!({"Hyphae": {"quest": KESTRL}}),
        json!({"Hyphae": {"quest": KESTRL, "document": PLAN}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "README.md"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "Open"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "open/"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "open.md"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "plans/open"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": " open"}}),
        json!({"Hyphae": {"quest": KESTRL, "document": "open", "after": KESTRL}}),
        json!({"Hyphae": {"document": "open"}}),
    ];
    for ask in others {
        let refused = answered(&room, ask.clone()).await;
        assert_eq!(
            refused,
            json!({"Err": "this process runs in no hold here"}),
            "{ask} is refused a process in no hold"
        );
    }
}

// HBZALA 50648724, bounds (b) and (d): a process below any hold is
// judged by that hold, so a strict one is refused a view as it is
// everything; and a process the node can't tell from one that took its
// number is no hold's either.
#[tokio::test]
async fn a_strict_hold_is_refused_a_view_and_a_fenced_one_reads_it() {
    let strict = tempfile::tempdir().expect("a temporary folder");
    let room = roomed(strict.path(), "\"strict\"", Some(P4242));
    let refused = answered(&room, view_of(KESTRL)).await;
    assert!(
        (refused["Err"].as_str()).is_some_and(|why| why.contains("runs in the strict fence")),
        "a strict hold reads no view: {refused}"
    );
    assert!(
        room.hyphae.records().is_empty(),
        "nor is the store looked at for it"
    );

    let fenced = tempfile::tempdir().expect("a temporary folder");
    let room = roomed(fenced.path(), "\"fence\"", Some(P4242));
    let view = answered(&room, view_of(KESTRL)).await;
    assert_eq!(
        open_items(&view).as_array().map(Vec::len),
        Some(1),
        "{view}"
    );

    // A process in no hold whose start can't be read is told from none
    // that took its number, and where sessions run as the node's own
    // account none is told from a process in no hold.
    let taken = tempfile::tempdir().expect("a temporary folder");
    let room = roomed(taken.path(), "\"fence\"", None);
    let stat = (taken.path().join("proc")).join(std::process::id().to_string());
    std::fs::remove_file(stat.join("stat")).expect("its start is taken away");
    let refused = answered(&room, view_of(KESTRL)).await;
    assert_eq!(
        refused,
        json!({"Err": "the process that asked can't be told from one that took its number since"}),
    );
    let own = tempfile::tempdir().expect("a temporary folder");
    let mut room = roomed(own.path(), "\"fence\"", None);
    room.starts_apart = false;
    let refused = answered(&room, view_of(KESTRL)).await;
    assert!(
        (refused["Err"].as_str()).is_some_and(|why| why.contains("run as its own account")),
        "{refused}"
    );
}

// The log names who asked: a process in no hold by its number and its
// account, so no line reads as a session's.
#[test]
fn the_log_names_a_process_in_no_hold_by_its_number_and_account() {
    let one = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .expect("a runtime");
    one.block_on(async {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let room = roomed(dir.path(), "\"fence\"", None);
        let (answers, mut answer) = tokio::sync::mpsc::unbounded_channel();
        let mut client = client_of(&room);
        std::thread::spawn(move || {
            let _ = answers.send(client.ask(&view_of(KESTRL)));
        });
        let view = answer.recv().await.expect("an answer");
        assert!(view["Ok"].is_object(), "the view is answered: {view}");
        // The runtime's one blocking thread read the store and said so.
        let said = tokio::task::spawn_blocking(crate::lines::said)
            .await
            .expect("its lines");
        let (pid, account) = (std::process::id(), rustix::process::geteuid().as_raw());
        let line = format!(
            "mycelium: process {pid} of account {account}, in no hold here, asked for \
             {KESTRL}'s open view, which was sent"
        );
        assert!(said.contains(&line), "who asked, and for what: {said:?}");
    });
}

// A room's own copy of a quest may be old, and its node knows only its
// own sessions: the machine it hangs from holds the quest whole and
// knows who works on it.
#[tokio::test]
async fn a_room_that_hangs_from_a_machine_asks_it_for_a_view_of_a_quest_it_holds_too() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = hanging(dir.path(), "\"fence\"");
    let carry = json!({"Carry": {"machine": "osprey", "reopens": true, "hyphae": true}});
    let (mut lines, mut writing) = dialled(&room, &carry).await;

    let mut read = asking(&room, view_of(SKIFF));
    let asked = handed(&mut lines, &mut read).await;
    assert_eq!(
        asked,
        json!({"ask": 0, "asked": {"Hypha": {
            "quest": SKIFF, "document": "open", "by": "the worker's session in 5e551011",
        }}}),
        "the view's word, of a quest the room's own index holds"
    );
    let open = json!({"summary": null, "documents": [], "holders": [
        {"address": "7WRKR1", "machine": "tern", "state": "busy", "since": null,
         "last_turn": null},
    ], "home": false, "more": false});
    let answer = json!({"Ok": {"Hypha": {
        "record": record_of(SKIFF), "document": {"Open": open},
    }}});
    said(&mut writing, &json!({"ask": 0, "reply": answer})).await;
    assert_eq!(
        read.await.expect("the reader's run"),
        read_of("osprey", &answer),
        "read as osprey said it, and said to be osprey's"
    );

    // What osprey refuses is said as what came of asking it for a view.
    let mut read = asking(&room, view_of(SKIFF));
    let asked = handed(&mut lines, &mut read).await;
    let refusal = json!({"Err": "osprey is too old to answer a view"});
    said(
        &mut writing,
        &json!({"ask": asked["ask"], "reply": refusal}),
    )
    .await;
    assert_eq!(
        read.await.expect("the reader's run"),
        json!({"Err": "a quest's open view is asked of osprey, the machine this node hangs \
                       from, which holds the quest whole and knows who works on it: osprey is \
                       too old to answer a view"}),
    );
}
