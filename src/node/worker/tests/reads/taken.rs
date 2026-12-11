//! A read of the realm asked by a process the node can't tell from
//! one that took its asker's number since. A module of `../reads.rs`
//! that shares its helpers.
//!
//! On a node that reads no process's start, as a Mac's, the number
//! is all the node has of who asks. What it reads of the number's
//! hold is said first, and a hold that would else read the realm is
//! refused as such a process, so no hold reads the realm there.
//! Pinned as it stands, since no case ran a read of the realm where
//! no start is read (our own review of a cure of what a taken number
//! is told, 11 December 2026).
//!
//! Not run here, on a node that reads no start: any ask but for the
//! sessions; a hold the node said no fence of, one beside the node's
//! own account, and a folder of holds others may change, each
//! refused by what is read of it as a strict one is.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::super::super::Shared;
use super::{refused, room};
use crate::node::asker::Processes;
use crate::store::memory::Memory;

/// What such a read is refused with, whole.
const TAKEN: &str = "the process that asked can't be told from one that took its number since, \
                     so it reads its own machine's cells alone";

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
