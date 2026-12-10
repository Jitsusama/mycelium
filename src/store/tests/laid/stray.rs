//! What becomes of a stray presence: a file laid by hand that names a
//! machine no record is kept of and no link claims, as one that names
//! this machine itself is, since the store knows no name of its own.
//! Where the file is one the store reads, in a folder of the
//! account's alone or the account's own in a shared one, it is a
//! session carried from a machine with no record: no look lets it go
//! while it is unmarked, a node's start marks it out of reach, and
//! the first look past a day from that mark takes it away. Where
//! another account laid it in a shared folder it is read as none, so
//! nothing marks it and it stands until its account takes it. The
//! file here is named for its session and carries no mark of its own.

use super::*;
use crate::store::{UNRECORDED_KEPT, let_go_unrecorded, memory, out_of_reach_of_unclaimed};

/// What a stray presence says: a session of skiff, a machine no
/// record is kept of.
fn stray() -> Value {
    json!({"session": "stray", "machine": "skiff", "addresses": ["LONE01"],
           "groups": [], "state": "listening"})
}

/// What becomes of the one presence `store` holds, which names
/// skiff: it reads as a session that lives and is in reach, and no
/// look lets it go, however late, until a start's sweep marks it
/// out of reach; it stays for a day from that mark, and the first
/// look past the day lets go of it.
fn the_one_presence_is_marked_at_a_start_and_let_go_a_day_on(store: &impl Store) {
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
    out_of_reach_of_unclaimed(store, before).expect("swept as a node starts");
    let since = store.presences()[0]
        .unreachable_since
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

    assert_eq!(
        let_go_unrecorded(store, since + UNRECORDED_KEPT + 1),
        ["skiff"],
        "past the day the look lets go of it"
    );
    assert!(store.presences().is_empty(), "and the presence is gone");
}

/// In a mesh that is the account's alone, a file laid by hand that
/// names a machine with no record is marked at a node's start and
/// taken away by the first look past a day.
#[test]
fn a_stray_presence_in_a_folder_of_the_accounts_alone_is_let_go_a_day_after_a_start() {
    let (_dir, mesh, claims) = unopened();
    for own in ["presence", "messages"] {
        fs::set_permissions(mesh.join(own), fs::Permissions::from_mode(0o755)).expect("its own");
    }
    let store = Folders::open(&mesh, &claims).expect("the folders open");
    let file = mesh.join("presence/stray.json");
    fs::write(&file, stray().to_string()).expect("laid by hand");

    the_one_presence_is_marked_at_a_start_and_let_go_a_day_on(&store);
    assert!(!file.exists(), "the file itself is taken away");
}

/// The fake does as the folders do.
#[test]
fn the_fake_lets_go_of_a_stray_presence_as_the_folders_do() {
    let store = memory::Memory::default();
    let mut said = stray();
    said.as_object_mut().expect("an object").remove("machine");
    store.put_presence("stray", "skiff", &said).expect("kept");

    the_one_presence_is_marked_at_a_start_and_let_go_a_day_on(&store);
}

/// In a worker machine's shared presence folder, the same file laid
/// as the node's account's own, with no copy kept of it, is read and
/// goes the same way: the control of the one another account laid.
#[test]
fn a_stray_presence_of_the_accounts_own_in_a_shared_folder_is_let_go_the_same() {
    let (_dir, store, messages, _own) = room();
    let presence = messages.parent().expect("the mesh").join("presence");
    lay(&presence, "stray", &stray(), false);

    the_one_presence_is_marked_at_a_start_and_let_go_a_day_on(&store);
    assert!(
        !presence.join("stray.json").exists(),
        "the file itself is taken away"
    );
}

/// In a worker machine's shared presence folder a file another
/// account laid is read as none, whatever it says: no start's sweep
/// marks it, no look lets go of it, and it stands as it was laid,
/// its account's to take.
#[test]
fn a_stray_presence_another_account_laid_in_a_shared_folder_is_read_as_none_and_left() {
    let (_dir, store, messages, _own) = room();
    let presence = messages.parent().expect("the mesh").join("presence");
    lay(&presence, "stray", &stray(), true);

    assert!(store.presences().is_empty(), "it is no presence");
    out_of_reach_of_unclaimed(&store, now()).expect("swept as a node starts");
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
        "it stands as it was laid"
    );
}
