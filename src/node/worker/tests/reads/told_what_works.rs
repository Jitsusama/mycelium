//! The tests of how a strict hold's refusal of the realm ends: by
//! the call that reads what it may, and that the fence is why no ask
//! reads more. A module of `../reads.rs` that shares its helpers.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use serde_json::json;

use super::super::refusals::READS_ITS_CELLS;
use super::{client_of, refused, room, room_below, says_its_fence};
use crate::node::tests::P4343;

// A lead's ruling of 11 December 2026: a refusal ends by the call
// that works from where its asker stands. A hold its node started
// in the strict fence is refused the realm in these words, whole.
#[tokio::test]
async fn a_hold_started_strict_is_refused_the_realm_by_the_call_that_reads_its_cells() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let beside = room_below(dir.path(), Some("\"fence\""), Some(P4343));
    let said = dir.path().join("held").join("b0b0d1ce.fenced");
    fs::write(&said, "\"strict\"").expect("its fence is said");
    fs::set_permissions(&said, fs::Permissions::from_mode(0o600))
        .expect("its fence is the node's alone to write");

    let why = refused(&beside, json!("Sessions")).await;

    assert_eq!(
        why,
        format!(
            "b0b0d1ce runs in the strict fence, so it reads its own machine's cells alone: what \
             a strict session reads, a stranger's text may ask it to say; {READS_ITS_CELLS}"
        ),
        "what is wrong as it was said, then the call that works and that the fence is why"
    );
}

// The same, for a connection that read before a session of its hold
// said it runs strict: its next read is refused in these words,
// whole.
#[tokio::test]
async fn a_connection_refused_since_its_hold_said_strict_is_told_the_same_call() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = room(dir.path(), Some("\"fence\""));
    let mut wire = client_of(&room);
    let mut wire = tokio::task::spawn_blocking(move || {
        let read = wire.ask(&json!("Sessions"));
        assert!(read["Ok"]["Sessions"].is_array(), "it reads: {read}");
        wire
    })
    .await
    .expect("the reader's run");
    says_its_fence(&room, "01c3", Some(json!("strict"))).await;

    let refused = tokio::task::spawn_blocking(move || wire.ask(&json!("Sessions")))
        .await
        .expect("the reader's run");

    assert_eq!(
        refused,
        json!({"Err": format!(
            "5e551011 runs in the strict fence, as its session has said since this connection \
             opened, so it reads its own machine's cells alone; {READS_ITS_CELLS}"
        )}),
        "what is wrong as it was said, then the call that works and that the fence is why"
    );
}
