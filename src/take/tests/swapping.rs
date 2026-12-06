//! Two builds of one revision aren't swapped between two rooms.
//!
//! The floor takes a build of the revision the node runs, so that the
//! machine that made a room can move it sideways. Once a take crosses
//! from either end of a link, two rooms that each ran a build of one
//! revision would each take the other's, prove it and pass it back,
//! without end. So a room passed another build of the revision it
//! runs keeps its own, and says so as its answer.

use super::passed::{Here, Unread};
use super::*;
use crate::declared::Declared;
use crate::facts;

/// Takes `take` on `given`'s machine as one a room beside it passed
/// on.
async fn passed_here(given: &Given, take: &Take) -> Result<Value, String> {
    passed_on(given, take).await
}

/// Whether skiff, which declares `declared` and was made by `maker`,
/// hears a take the machine `from` asked through its link as one a
/// room beside it passed on.
fn heard_as_passed(
    declared: Option<&Declared>,
    maker: Result<Option<String>, String>,
    from: Option<&str>,
) -> bool {
    let here = Here {
        name: "skiff",
        declared: Ok(declared),
        maker,
        built_for: (facts::SYSTEM, std::env::consts::ARCH),
    };
    passed::by_a_room(&here, from)
}

/// As [`heard_as_passed`] answers, for a skiff nothing made that
/// can't read what it declares of itself.
fn heard_unread_as_passed(from: Option<&str>) -> bool {
    let here = Here {
        name: "skiff",
        declared: Err(Unread),
        maker: Ok(None),
        built_for: (facts::SYSTEM, std::env::consts::ARCH),
    };
    passed::by_a_room(&here, from)
}

/// A machine whose node runs a build of its store at revision 2000,
/// that build, and another in its store that says `revision`.
fn running_beside(revision: &str) -> (Stood, PathBuf, PathBuf) {
    let mut tern = stood();
    let ran = tern.build_at("aaa-running", true, Some("2000\n"));
    tern.given.runs = ran.join("bin/mycelium");
    let other = tern.build_at("bbb-other", true, Some(revision));
    (tern, ran, other)
}

#[tokio::test]
async fn a_room_passed_another_build_of_the_revision_it_runs_keeps_its_own() {
    let (tern, ran, same) = running_beside("2000\n");
    let said = passed_here(&tern.given, &mycelium_at(&same))
        .await
        .expect("it is answered, and not refused");
    assert_eq!(said["ended"], "kept its own");
    assert_eq!(
        said["why"],
        format!(
            "{} is revision 2000, the revision of the build this node runs, {}: a room \
             passed another build of the revision it runs keeps its own",
            same.display(),
            ran.display()
        )
    );
    assert_eq!(tern.linked(), None, "no link is pointed");
    assert_eq!(tern.restarts.load(Ordering::SeqCst), 0);
    assert_eq!(tern.fact(), None, "and no fact is kept of it");
    assert!(
        !tern.given.links.join(pointed::FETCHED).exists(),
        "nor is the build held by a root of the node's"
    );
}

#[tokio::test]
async fn a_newer_build_passed_on_and_one_of_its_revision_asked_outright_are_taken() {
    let (tern, _, newer) = running_beside("2001\n");
    let said = passed_here(&tern.given, &mycelium_at(&newer))
        .await
        .expect("a newer build passed on is taken");
    assert_eq!(said["ended"], "restarting");
    assert_eq!(tern.linked(), Some(newer));

    // What the machine that made a room asks it stays a take of that
    // build: a sideways move is its to make.
    let (tern, _, same) = running_beside("2000\n");
    let said = here(&tern.given, &mycelium_at(&same))
        .await
        .expect("a build of the same revision asked outright is taken");
    assert_eq!(said["ended"], "restarting");
    assert_eq!(tern.linked(), Some(same));

    // A node that can't tell which build it runs holds one to no
    // revision, passed on or not.
    let (mut tern, _, same) = running_beside("2000\n");
    tern.given.runs = tern.dir.path().join("elsewhere/bin/mycelium");
    let said = passed_here(&tern.given, &mycelium_at(&same))
        .await
        .expect("it is taken");
    assert_eq!(said["ended"], "restarting");
}

#[test]
fn a_take_is_one_a_room_passed_on_only_where_a_room_hears_another_than_its_maker() {
    let room = Declared {
        costs_money: true,
        ..Declared::default()
    };
    let made_by = |maker: &str| Ok(Some(maker.to_owned()));
    assert!(
        heard_as_passed(Some(&room), made_by("heron"), Some("tern")),
        "a room hears the room beside it"
    );
    assert!(
        heard_as_passed(Some(&room), Ok(None), Some("tern")),
        "as does one kept as made by no machine"
    );
    assert!(
        !heard_as_passed(Some(&room), made_by("heron"), Some("heron")),
        "the machine that made it asks a take of its own"
    );
    assert!(
        !heard_as_passed(Some(&room), made_by("heron"), None),
        "as does whoever asks at its own socket"
    );
    assert!(
        !heard_as_passed(Some(&room), made_by("heron"), Some("skiff")),
        "and it passes nothing on to itself"
    );
    assert!(
        !heard_as_passed(Some(&Declared::default()), made_by("heron"), Some("tern")),
        "a lasting machine is no room"
    );
    assert!(
        !heard_as_passed(None, made_by("heron"), Some("tern")),
        "nor is one that declares nothing"
    );
    assert!(
        !heard_as_passed(
            Some(&room),
            Err("permission denied".to_owned()),
            Some("tern")
        ),
        "a room that can't tell its maker apart takes each as its maker's"
    );
    assert!(
        !heard_unread_as_passed(Some("tern")),
        "as does a machine that can't read what it declares, which passes nothing on"
    );
}
