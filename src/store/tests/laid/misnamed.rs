//! A presence file that names a machine, under a name its session is
//! not of, in a presence folder of the account's alone. The store
//! finds a carried presence again by its session's name alone, so
//! one under another name was read as a presence nothing ended, and
//! held the name it sat under against that name's own session. No
//! end of a link writes one so: it stands for no session and holds
//! no place, in the folder's reading and where the store asks for a
//! presence by its name.
//!
//! Each case lays such files by hand, saying a session of skiff's:
//!
//! - four of them (under a name that is no session's, under a name
//!   another session might bear, under its session's name with a
//!   part after it, and named for a session that is no name the
//!   mesh gives) beside one named for its session: the one alone is
//!   read, in a reading whole with nothing left out, a start's
//!   sweep marks it, the four stand as laid, and the log says once
//!   that such a file stands for no session;
//! - one under its session's name in other letters' case, with no
//!   file beside it: read as none;
//! - one under `tern01.json`: tern's word of its session `tern01`
//!   is taken and written over it;
//! - the same: this machine's own session `tern01` is held over it;
//! - the same, laid over the file of a session `tern01` held here:
//!   that session's leases are still put;
//! - the same: asked to mark `tern01` out of reach as skiff's, the
//!   store answers with no error and the file is as laid;
//! - the same: asked to let go of `tern01` as skiff's, likewise;
//! - one under `copy.json` and then a second under `other.json` in
//!   one store, and one under `co py.json` in another: the log's
//!   line names the first, says nothing of the second, and says of
//!   the third only that its name is none a session bears;
//! - one under `copy.json`, laid again saying the session `copy`:
//!   read as none, then as that session.
//!
//! And what stands as it did: a file that says no `machine`, and
//! one whose `machine` is null, are read whatever their name; one
//! whose `machine` is a number is no presence under any name; a
//! file named for its session, of skiff's, still refuses tern's
//! word of that session; and so does one asked for in other
//! letters' case than its session's, as a volume that folds case
//! answers a name asked.
//!
//! No case runs on a volume that folds letters' case.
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

/// What a session `tern01` says of itself, on whichever machine.
fn tern01() -> Value {
    json!({"session": "tern01", "addresses": ["TERN01"], "groups": [], "state": "listening"})
}

/// The session of each presence `store` reads, in order.
fn sessions_of(store: &Folders) -> Vec<String> {
    let mut sessions: Vec<String> = (store.presences().into_iter())
        .map(|presence| presence.session)
        .collect();
    sessions.sort();
    sessions
}

/// The line the log says of such a file, `named` as it names it.
fn line_of(named: &str) -> String {
    format!(
        "the presence {named} says a machine carries a session its name is not of, so it \
         stands for no session here and holds no place, as each such file in the presence \
         folder does from here on"
    )
}

#[test]
fn a_carried_presence_under_a_name_its_session_is_not_of_is_read_as_none() {
    let (_dir, store, presence) = alone();
    let misnamed = [
        "copy.json",
        "tern01.json",
        "stray.json.json",
        "no name.json",
    ];
    lay_as(&presence, "copy.json", &carried("stray"), 0o644);
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);
    lay_as(&presence, "stray.json.json", &carried("stray"), 0o644);
    lay_as(&presence, "no name.json", &carried("no name"), 0o644);
    lay_as(&presence, "stray.json", &carried("stray"), 0o644);
    let laid = misnamed.map(|name| fs::read(presence.join(name)).expect("as laid"));

    assert_eq!(
        sessions_of(&store),
        ["stray"],
        "the one named for its session is read, once"
    );
    let reading = store.reading();
    assert!(
        reading.whole && !reading.left_out,
        "in a reading whole, with nothing left out"
    );
    out_of_reach_of_unclaimed(&store, now()).expect("swept as a node's start sweeps");
    let marked = store.presences();
    assert_eq!(marked.len(), 1, "still the one: {marked:?}");
    assert!(
        marked[0].unreachable_since.is_some(),
        "which the sweep finds by its name and marks"
    );
    assert_eq!(
        misnamed.map(|name| fs::read(presence.join(name)).expect("still there")),
        laid,
        "the four stand as laid"
    );
    assert_eq!(
        lines_saying("a session its name is not of"),
        1,
        "the log says once that such a file stands for no session"
    );
}

#[test]
fn a_file_under_its_sessions_name_in_other_letters_case_is_read_as_none() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "STRAY.json", &carried("stray"), 0o644);

    assert!(
        sessions_of(&store).is_empty(),
        "the folder says its name letter for letter, and it is not its session's"
    );
    assert_eq!(lines_saying("a session its name is not of"), 1);
}

#[test]
fn a_put_for_the_session_such_a_files_name_is_of_is_written_over_it() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);

    (store.put_presence("tern01", "tern", &tern01())).expect("tern's word of its session is taken");

    let held = store.presences();
    assert_eq!(held.len(), 1, "the one presence: {held:?}");
    assert_eq!(held[0].session, "tern01");
    assert_eq!(
        held[0].elsewhere.as_deref(),
        Some("tern"),
        "written over the file laid under its name"
    );
}

#[test]
fn this_machines_own_session_is_held_over_such_a_file() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);

    (store.put_own_presence("tern01", &tern01())).expect("the session is held here");

    let held = store.presences();
    assert_eq!(held.len(), 1, "the one presence: {held:?}");
    assert_eq!(held[0].session, "tern01");
    assert_eq!(held[0].elsewhere, None, "as this machine's own");
}

#[test]
fn this_machines_own_leases_are_put_though_such_a_file_lies_over_its_session() {
    let (_dir, store, presence) = alone();
    let leases = presence.with_file_name("leases");
    fs::create_dir_all(&leases).expect("the folder");
    fs::set_permissions(&leases, fs::Permissions::from_mode(0o755)).expect("its own");
    (store.put_own_presence("tern01", &tern01())).expect("the session is held here");
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);
    let change = json!({"kind": "change", "subject": "a.nix:b.nix"});

    (store.put_own_leases("tern01", std::slice::from_ref(&change)))
        .expect("the file over it is no presence of another's, so the leases are the node's");

    assert_eq!(
        store.holdings(),
        [json!({"session": "tern01", "leases": [change]})],
        "and they are read"
    );
}

#[test]
fn such_a_file_is_not_marked_by_the_name_it_sits_under() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);
    let laid = fs::read(presence.join("tern01.json")).expect("as laid");

    (store.mark_unreachable("tern01", "skiff", now(), Some(now()), now()))
        .expect("asked to mark tern01 out of reach as skiff's");

    assert_eq!(
        fs::read(presence.join("tern01.json")).expect("still there"),
        laid,
        "it is no presence of tern01, so nothing is marked"
    );
}

#[test]
fn such_a_file_is_not_let_go_by_the_name_it_sits_under() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "tern01.json", &carried("stray"), 0o644);
    let laid = fs::read(presence.join("tern01.json")).expect("as laid");

    (store.remove_presence("tern01", "skiff")).expect("asked to let go of tern01 as skiff's");

    assert_eq!(
        fs::read(presence.join("tern01.json")).expect("still there"),
        laid,
        "it is no presence of tern01, so nothing is let go"
    );
}

#[test]
fn the_log_names_such_a_file_only_by_a_name_a_session_may_bear() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "copy.json", &carried("stray"), 0o644);
    assert!(sessions_of(&store).is_empty(), "read as none");
    lay_as(&presence, "other.json", &carried("stray"), 0o644);
    assert!(sessions_of(&store).is_empty(), "the second too");
    let (_dir, store, presence) = alone();
    lay_as(&presence, "co py.json", &carried("stray"), 0o644);
    assert!(sessions_of(&store).is_empty(), "read as none");

    let said = crate::lines::said();
    let of_such: Vec<&String> = (said.iter())
        .filter(|line| line.contains("a session its name is not of"))
        .collect();
    assert_eq!(
        of_such,
        [
            &line_of("copy.json"),
            &line_of("under a name no session bears")
        ],
        "once a store, whichever file, the last one's name unsaid"
    );
}

#[test]
fn such_a_file_is_read_again_once_it_is_laid_anew_for_its_session() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "copy.json", &carried("stray"), 0o644);
    assert!(sessions_of(&store).is_empty(), "read as none");

    lay_as(&presence, "copy.json", &carried("copy"), 0o644);

    assert_eq!(
        sessions_of(&store),
        ["copy"],
        "its stamp moved, and it is read"
    );
}

// The control: a file that says no machine, or a null one, reads as
// a session of this machine's own and is judged as it was, whatever
// its name. That is the file's own word, which this leaves as it is.
#[test]
fn a_presence_that_names_no_machine_is_read_whatever_its_name() {
    for machine in [None, Some(Value::Null)] {
        let (_dir, store, presence) = alone();
        let mut own = carried("stray");
        let fields = own.as_object_mut().expect("an object");
        fields.remove("machine");
        fields.extend(machine.clone().map(|null| ("machine".to_owned(), null)));
        lay_as(&presence, "copy.json", &own, 0o644);

        let held = store.presences();
        assert_eq!(held.len(), 1, "read as it was, {machine:?}: {held:?}");
        assert_eq!(held[0].session, "stray");
        assert_eq!(held[0].elsewhere, None, "as this machine's own");
    }
    assert_eq!(
        lines_saying("a session its name is not of"),
        0,
        "and nothing is said of either"
    );
}

// The control of the put written over such a file: one named for
// its session is skiff's word of it, and tern's is refused.
#[test]
fn a_put_from_another_machine_is_refused_by_a_file_named_for_its_session() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "tern01.json", &carried("tern01"), 0o644);
    let laid = fs::read(presence.join("tern01.json")).expect("as laid");

    let refused = (store.put_presence("tern01", "tern", &tern01()))
        .expect_err("tern01 is skiff's session by the file named for it");

    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(
        fs::read(presence.join("tern01.json")).expect("still there"),
        laid,
        "and the file is as laid"
    );
}

// A machine that is no word makes the file no presence at all, as
// it was, whatever its name: it is not asked whose name it bears.
#[test]
fn a_file_whose_machine_is_a_number_is_no_presence_under_any_name() {
    for name in ["copy.json", "stray.json"] {
        let (_dir, store, presence) = alone();
        let mut odd = carried("stray");
        odd["machine"] = json!(7);
        lay_as(&presence, name, &odd, 0o644);

        assert!(sessions_of(&store).is_empty(), "no presence as {name}");
    }
    assert_eq!(
        lines_saying("a session its name is not of"),
        0,
        "and nothing is said of either"
    );
}

// A volume that folds letters' case answers a name asked in another
// case with the session's own file, so a name asked is held as its
// session's whatever the case of its letters: skiff's word stands,
// and tern's is refused, as it was. Here the file is laid under the
// other case itself, which a volume that folds none reads the same.
#[test]
fn a_put_asked_in_other_letters_case_than_a_files_session_is_refused_as_it_was() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "TERN01.json", &carried("tern01"), 0o644);
    let laid = fs::read(presence.join("TERN01.json")).expect("as laid");
    let mut word = tern01();
    word["session"] = json!("TERN01");

    let refused = (store.put_presence("TERN01", "tern", &word))
        .expect_err("the file answers to the name asked, and says a session of skiff's");

    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(
        fs::read(presence.join("TERN01.json")).expect("still there"),
        laid,
        "and the file is as laid"
    );
}
