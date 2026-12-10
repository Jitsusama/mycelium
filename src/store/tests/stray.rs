//! A presence that names a machine no record is kept of and no link
//! claims, as a file laid by hand that names this machine itself is:
//! the store knows no name of its own, so such a file is one more
//! session carried from a machine with no record. A node's start
//! marks it out of reach, and a day on the node's minute lets it go.
//! One body of asserts runs over the folders and over the fake.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use serde_json::json;

use crate::store::folders::Folders;
use crate::store::{Store, UNRECORDED_KEPT, let_go_unrecorded, memory, out_of_reach_of_unclaimed};

/// A store over folders of its own.
fn folders() -> (tempfile::TempDir, Folders) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (mesh, claims) = (dir.path().join("mesh"), dir.path().join("claims"));
    let presence = mesh.join("presence");
    fs::create_dir_all(&presence).expect("the presence folder");
    fs::create_dir_all(&claims).expect("the claims");
    // This account's alone to write in, whatever this run's mask.
    for own in [&presence, &mesh, &claims] {
        fs::set_permissions(own, fs::Permissions::from_mode(0o755)).expect("its own");
    }
    let store = Folders::open(&mesh, &claims).expect("the folders open");
    (dir, store)
}

/// What becomes of the one presence `store` holds, which names
/// skiff, a machine it keeps no record of: it reads as a session
/// that lives until a start's sweep marks it out of reach, stays for
/// a day from then, and is let go by the first look past the day.
fn a_presence_under_no_record_is_marked_at_a_start_and_let_go_a_day_on(store: &impl Store) {
    let held = store.presences();
    assert_eq!(held.len(), 1, "the one presence reads: {held:?}");
    assert_eq!(held[0].elsewhere.as_deref(), Some("skiff"));
    assert!(held[0].lives, "it reads as living, as any carried here");
    assert_eq!(held[0].unreachable_since, None, "and as in reach so far");
    assert!(
        let_go_unrecorded(store, i64::MAX).is_empty(),
        "unmarked, no look lets it go, however late"
    );

    let before = jiff::Timestamp::now().as_millisecond();
    out_of_reach_of_unclaimed(store, before).expect("swept as a node starts");
    let since = store.presences()[0]
        .unreachable_since
        .expect("the sweep marks it out of reach");
    assert!(since >= before, "from the sweep, no link having reached it");
    assert!(
        let_go_unrecorded(store, since + UNRECORDED_KEPT).is_empty(),
        "it stays through the day"
    );
    assert_eq!(store.presences().len(), 1);

    assert_eq!(
        let_go_unrecorded(store, since + UNRECORDED_KEPT + 1),
        ["skiff"],
        "past the day the look lets go of it"
    );
    assert!(store.presences().is_empty(), "and the presence is gone");
}

/// A file laid by hand in the folders' presence that names a machine
/// is marked at a node's start and let go a day on, whoever wrote it
/// and whatever name it gives, this machine's own among them.
#[test]
fn a_file_laid_by_hand_that_names_a_machine_is_let_go_a_day_after_a_start() {
    let (dir, store) = folders();
    let stray = json!({"session": "stray", "machine": "skiff", "addresses": ["LONE01"],
                       "groups": [], "state": "listening"});
    let file = dir.path().join("mesh/presence/stray.json");
    fs::write(&file, stray.to_string()).expect("laid by hand");

    a_presence_under_no_record_is_marked_at_a_start_and_let_go_a_day_on(&store);
    assert!(!file.exists(), "the file itself is taken away");
}

/// The fake does as the folders do.
#[test]
fn the_fake_lets_go_of_a_presence_under_no_record_as_the_folders_do() {
    let store = memory::Memory::default();
    let stray = json!({"session": "stray", "addresses": ["LONE01"], "groups": [],
                       "state": "listening"});
    store.put_presence("stray", "skiff", &stray).expect("kept");

    a_presence_under_no_record_is_marked_at_a_start_and_let_go_a_day_on(&store);
}
