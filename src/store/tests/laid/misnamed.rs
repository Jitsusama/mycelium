//! A presence file that says it is carried from a machine, under a
//! session its name is not of, in a presence folder of the account's
//! alone. The store finds a carried presence again by its session's
//! name alone, to mark it out of reach and to let go of it, so one
//! under another name was read as a presence that nothing ended. No
//! end of a link writes one so: it is read as none, which the log
//! says once however many there are.
//!
//! The row of our own review of the pins in `stray.rs` (10 December
//! 2026), which the seat that reads for the machines' safety ranked
//! as a face of a presence believed from its own record.

use super::*;
use crate::store::out_of_reach_of_unclaimed;

/// A store on a mesh whose presence folder is the account's alone,
/// with that folder.
fn alone() -> (tempfile::TempDir, Folders, PathBuf) {
    let (dir, mesh, claims) = unopened();
    for own in ["presence", "messages"] {
        fs::set_permissions(mesh.join(own), fs::Permissions::from_mode(0o755)).expect("its own");
    }
    let store = Folders::open(&mesh, &claims).expect("the folders open");
    (dir, store, mesh.join("presence"))
}

/// What a presence of `session` carried from skiff says.
fn carried(session: &str) -> Value {
    json!({"session": session, "machine": "skiff", "addresses": ["LONE01"],
           "groups": [], "state": "listening"})
}

/// The session of each presence `store` reads, in order.
fn sessions_of(store: &Folders) -> Vec<String> {
    let mut sessions: Vec<String> = (store.presences().into_iter())
        .map(|presence| presence.session)
        .collect();
    sessions.sort();
    sessions
}

#[test]
fn a_carried_presence_under_a_name_its_session_is_not_of_is_read_as_none() {
    let (_dir, store, presence) = alone();
    // One under a name that is no session's, one under a name
    // another session might bear, and one whose session is no name
    // the mesh gives; then the one named for its session.
    lay_as(&presence, "copy.json", &carried("stray"), 0o644);
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);
    lay_as(&presence, "odd.json", &carried("no name"), 0o644);
    lay_as(&presence, "stray.json", &carried("stray"), 0o644);

    assert_eq!(
        sessions_of(&store),
        ["stray"],
        "the one named for its session is read, once"
    );
    out_of_reach_of_unclaimed(&store, now()).expect("swept as a node's start sweeps");
    let marked = store.presences();
    assert_eq!(marked.len(), 1, "still the one: {marked:?}");
    assert!(
        marked[0].unreachable_since.is_some(),
        "which the sweep finds by its name and marks"
    );
    assert_eq!(
        lines_saying("says it is carried from a machine, of a session its name is not of"),
        1,
        "the log says once that such a file is read as none"
    );
}

// The control: a file that names no machine is this machine's own
// session's, judged as it was whatever its name, so the one read
// here is read as it was before.
#[test]
fn a_presence_that_names_no_machine_is_read_whatever_its_name() {
    let (_dir, store, presence) = alone();
    let mut own = carried("stray");
    own.as_object_mut().expect("an object").remove("machine");
    lay_as(&presence, "copy.json", &own, 0o644);

    assert_eq!(
        sessions_of(&store),
        ["stray"],
        "read as its session, as before"
    );
    assert_eq!(
        lines_saying("of a session its name is not of"),
        0,
        "and nothing is said of it"
    );
}
