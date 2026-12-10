//! What one sweep and the looks after it do with a stray presence: a
//! file laid by hand, named for its session and bearing no mark of
//! its own, that names a machine no record is kept of and no link
//! claims. The store is given no name of its own, so by its source
//! a file that names this machine is one such; no case here names
//! it apart. The sweep is the one a node's start runs.
//!
//! Where the store reads the file, no look lets it go unmarked, the
//! sweep marks it out of reach, and the first look past a day from
//! that mark takes it away. It is read in a folder of the account's
//! alone; and in a shared folder opened at its strictest where it
//! is laid since as the account's own that no other may write in
//! place. Where the store reads it as none, the sweep marks nothing
//! and the look lets go of nothing, and after the two the file is as
//! it was laid. It is read as none in that shared folder where it
//! is laid as another account's, or as the account's own that its
//! group may write in place. A test runs as one account, so another
//! account's file is one of a mode `lay` gives it, as throughout
//! these tests. What else of the store writes over such a file is
//! no case here.

use std::time::{Duration, Instant};

use super::*;
use crate::store::{UNRECORDED_KEPT, let_go_unrecorded, memory, out_of_reach_of_unclaimed};

/// As long as a look is asked again where it lets go of nothing: it
/// claims the machine the sweep claimed and let go a moment before,
/// and a program another test started in between may hold that
/// claim's lock until it runs.
const CLAIMED_WITHIN: Duration = Duration::from_secs(30);

/// What a stray presence says: a session of skiff, a machine no
/// record is kept of.
fn stray() -> Value {
    json!({"session": "stray", "machine": "skiff", "addresses": ["LONE01"],
           "groups": [], "state": "listening"})
}

/// What becomes of the one presence `store` holds, which names
/// skiff: it reads as a session that lives and is in reach, and no
/// look lets it go, however late, until the sweep marks it out of
/// reach; it stays for a day from that mark, and the first look
/// past the day lets go of it.
fn the_one_presence_is_marked_by_the_sweep_and_let_go_a_day_on(store: &impl Store) {
    let held = store.presences();
    assert_eq!(held.len(), 1, "the one presence reads: {held:?}");
    assert_eq!(held[0].elsewhere.as_deref(), Some("skiff"));
    assert!(held[0].lives, "it reads as living, as any carried here");
    assert_eq!(held[0].unreachable_since, None, "and as in reach so far");
    assert!(
        let_go_unrecorded(store, i64::MAX).is_empty(),
        "unmarked, no look lets it go, however late"
    );

    let before = now();
    out_of_reach_of_unclaimed(store, before).expect("swept as a node's start sweeps");
    let since = (store.presences().first())
        .and_then(|presence| presence.unreachable_since)
        .expect("the sweep marks it out of reach");
    assert!(
        (before..=now()).contains(&since),
        "from the sweep, no link having reached its machine: {since}"
    );
    assert!(
        let_go_unrecorded(store, since + UNRECORDED_KEPT).is_empty(),
        "it stays through the day"
    );
    assert_eq!(store.presences().len(), 1);

    let past = since + UNRECORDED_KEPT + 1;
    let asked = Instant::now();
    let mut let_go = let_go_unrecorded(store, past);
    while let_go.is_empty() && asked.elapsed() < CLAIMED_WITHIN {
        std::thread::yield_now();
        let_go = let_go_unrecorded(store, past);
    }
    assert_eq!(let_go, ["skiff"], "past the day the look lets go of it");
    assert!(store.presences().is_empty(), "and the presence is gone");
}

/// In a mesh that is the account's alone, a file laid by hand is
/// marked by the sweep and taken away by the first look past a day.
#[test]
fn a_stray_presence_in_a_folder_of_the_accounts_alone_is_let_go_a_day_after_the_sweep() {
    let (_dir, mesh, claims) = unopened();
    for own in ["presence", "messages"] {
        fs::set_permissions(mesh.join(own), fs::Permissions::from_mode(0o755)).expect("its own");
    }
    let store = Folders::open(&mesh, &claims).expect("the folders open");
    let file = mesh.join("presence/stray.json");
    fs::write(&file, stray().to_string()).expect("laid by hand");

    the_one_presence_is_marked_by_the_sweep_and_let_go_a_day_on(&store);
    assert!(!file.exists(), "the file itself is taken away");
}

/// The fake does the same with a presence put under a name it keeps
/// no record of. It lays no file: a presence is put with its machine
/// said apart, so the word is struck from what is put.
#[test]
fn the_fake_lets_go_of_a_presence_put_under_no_record_as_the_folders_do() {
    let store = memory::Memory::default();
    let mut said = stray();
    said.as_object_mut().expect("an object").remove("machine");
    store.put_presence("stray", "skiff", &said).expect("kept");

    the_one_presence_is_marked_by_the_sweep_and_let_go_a_day_on(&store);
}

/// In a worker machine's shared presence folder, opened at its
/// strictest, the file laid since as the account's own that no
/// other may write in place is read, and goes the same way: the
/// control of the two the store reads as none.
#[test]
fn a_stray_presence_the_account_alone_may_write_in_a_shared_folder_is_let_go_the_same() {
    let (_dir, store, messages, _own) = room();
    let presence = messages.parent().expect("the mesh").join("presence");
    lay(&presence, "stray", &stray(), false);

    the_one_presence_is_marked_by_the_sweep_and_let_go_a_day_on(&store);
    assert!(
        !presence.join("stray.json").exists(),
        "the file itself is taken away"
    );
}

/// In that folder the file laid as another account's, and the one
/// laid as the account's own that its group may write in place, are
/// each read as none: the sweep marks nothing, a look however late
/// lets go of nothing, and after the two the file is as it was laid.
#[test]
fn a_stray_presence_a_shared_folder_reads_as_none_is_left_by_the_sweep_and_the_look() {
    for anothers in [true, false] {
        let (_dir, store, messages, _own) = room();
        let presence = messages.parent().expect("the mesh").join("presence");
        if anothers {
            lay(&presence, "stray", &stray(), true);
        } else {
            lay_as(&presence, "stray.json", &stray(), 0o664);
        }

        assert!(store.presences().is_empty(), "it is no presence");
        out_of_reach_of_unclaimed(&store, now()).expect("swept as a node's start sweeps");
        assert!(
            store.presences().is_empty(),
            "the sweep marks nothing of it"
        );
        assert!(
            let_go_unrecorded(&store, i64::MAX).is_empty(),
            "and no look lets go of it, however late"
        );
        assert_eq!(
            fs::read(presence.join("stray.json")).ok(),
            Some(stray().to_string().into_bytes()),
            "it is as it was laid, another account's: {anothers}"
        );
    }
}
