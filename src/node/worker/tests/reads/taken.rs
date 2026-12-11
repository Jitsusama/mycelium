//! A read of the realm asked by a process the node can't tell from
//! one that took its asker's number since, where the node reads when
//! a process began: refused in fixed words that name no hold and say
//! no fence, whatever the hold that number names now would be
//! refused for. A module of `../reads.rs` that shares its helpers.
//!
//! The row the seat that reads for the machines' safety ranked on
//! our own review of the cells' read (10 December 2026): the refusal
//! named the hold the number's process runs in, and what the node
//! said of its fence, before the asker's start was read again.
//!
//! Not run here: a node that reads no process's start, as a Mac's,
//! where the number is all there is and the refusal is as it was; a
//! number taken while the node reads the hold; and what the node's
//! log says of either.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use serde_json::{Value, json};

use super::{client_of, room, started};
use crate::node::Shared;
use crate::store::memory::Memory;

/// What such a read is refused with, whole.
const TAKEN: &str = "the process that asked can't be told from one that took its number since, \
                     so it reads its own machine's cells alone";

/// Each kind of room whose one hold, 5e551011, is refused the realm
/// by its name, with the folder it stands in.
fn rooms_refused_by_name() -> Vec<(&'static str, tempfile::TempDir, Shared<Memory>)> {
    let made = |said: Option<&str>| {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let room = room(dir.path(), said);
        (dir, room)
    };
    let (strict_in, strict) = made(Some("\"strict\""));
    let (unsaid_in, unsaid) = made(None);
    let (beside_in, mut beside) = made(Some("\"fence\""));
    beside.starts_apart = false;
    let (open_in, open) = made(Some("\"fence\""));
    fs::set_permissions(
        open_in.path().join("held"),
        fs::Permissions::from_mode(0o777),
    )
    .expect("the folder of holds is opened");
    vec![
        ("a strict hold", strict_in, strict),
        ("a hold the node said no fence of", unsaid_in, unsaid),
        ("a hold beside its node's own account", beside_in, beside),
        ("a folder of holds others may change", open_in, open),
    ]
}

/// What `room` answers a connection that asks for the sessions, with
/// `between` run once the node has read who connected and before
/// the ask is sent.
async fn asked_after(room: &Shared<Memory>, between: impl FnOnce()) -> Value {
    let mut client = client_of(room);
    // The node has read who connected once its task waits on a line.
    tokio::task::yield_now().await;
    between();
    tokio::task::spawn_blocking(move || client.ask(&json!("Sessions")))
        .await
        .expect("the reader's run")
}

#[tokio::test]
async fn a_process_that_took_an_askers_number_is_refused_the_realm_in_words_that_name_no_hold() {
    for (what, dir, room) in rooms_refused_by_name() {
        let same = asked_after(&room, || ()).await;
        assert!(
            same["Err"]
                .as_str()
                .is_some_and(|why| why.contains("5e551011")),
            "the control, {what}: its asker is refused by its hold's name: {same}"
        );

        let taken = asked_after(&room, || started(dir.path(), 501)).await;
        assert_eq!(
            taken,
            json!({"Err": TAKEN}),
            "{what}: another process by then is told of no hold and no fence"
        );
    }
}

#[tokio::test]
async fn a_process_whose_start_the_node_never_read_is_refused_the_realm_in_those_words_too() {
    for (what, dir, room) in rooms_refused_by_name() {
        let stat = (dir.path().join("proc"))
            .join(std::process::id().to_string())
            .join("stat");
        fs::remove_file(stat).expect("its start is unsaid");

        let unread = asked_after(&room, || ()).await;
        assert_eq!(
            unread,
            json!({"Err": TAKEN}),
            "{what}: one of no start read is told of no hold and no fence"
        );
    }
}
