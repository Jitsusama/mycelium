//! What three looks at a folder say of a file under a name that is
//! not its session's own: the rule itself, asked with stamps of
//! files these cases lay, since no case can write between the looks
//! a store makes.
//!
//! Each case lays plain files in one folder, takes their stamps,
//! and asks the rule with a stamp for the look at the name before,
//! for the look at the session's own name, and for the look at the
//! name after:
//!
//! - the session's own file at the look before, at the look after,
//!   or at both: its session's own; another file at both: another;
//! - no file at one of the two looks at the name and the session's
//!   own file at the other: its session's own; none at both:
//!   another;
//! - a look the folder fails at the name, before or after: the
//!   other look answers, and both failed is another; none, or a
//!   failed look, at the session's own name: another, whatever the
//!   name gives;
//! - one file stamped, then given a second name and stamped under
//!   each: no two of those stamps are one entry, whichever is asked
//!   of which, and the rule answers another for them, the link laid
//!   before the looks, between them, or taken away between them.

use std::io;

use super::*;
use crate::store::folder::{Stamp, stamp_at};
use crate::store::folders::another_file;

/// A folder holding the plain files `own.json` and `other.json`,
/// and the stamp of each.
fn two_files() -> (tempfile::TempDir, Stamp, Stamp) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let laid = |name: &str| {
        fs::write(dir.path().join(name), name).expect("laid");
        (stamp_at(&dir.path().join(name)).expect("looked at")).expect("there")
    };
    let (own, other) = (laid("own.json"), laid("other.json"));
    (dir, own, other)
}

/// A look the folder fails.
fn failed() -> io::Result<Option<Stamp>> {
    Err(io::Error::other("the folder fails the look"))
}

#[test]
fn a_file_is_its_sessions_own_by_the_look_before_or_the_look_after() {
    let (_dir, own, other) = two_files();
    for (first, again, another, what) in [
        (own, own, false, "the very file at both looks"),
        (own, other, false, "at the look before alone"),
        (other, own, false, "at the look after alone"),
        (other, other, true, "another file at both"),
    ] {
        assert_eq!(
            another_file(Ok(Some(first)), Ok(Some(own)), Ok(Some(again))),
            another,
            "{what}"
        );
    }
}

#[test]
fn no_file_at_one_look_at_the_name_leaves_the_other_look_to_answer() {
    let (_dir, own, _other) = two_files();

    assert!(
        !another_file(Ok(None), Ok(Some(own)), Ok(Some(own))),
        "none before"
    );
    assert!(
        !another_file(Ok(Some(own)), Ok(Some(own)), Ok(None)),
        "none after"
    );
    assert!(
        another_file(Ok(None), Ok(Some(own)), Ok(None)),
        "none at either"
    );
}

#[test]
fn a_look_the_folder_fails_is_never_the_sessions_own() {
    let (_dir, own, _other) = two_files();

    assert!(
        another_file(failed(), Ok(Some(own)), failed()),
        "both looks at the name fail"
    );
    assert!(
        !another_file(failed(), Ok(Some(own)), Ok(Some(own))),
        "the look after still answers"
    );
    assert!(
        !another_file(Ok(Some(own)), Ok(Some(own)), failed()),
        "the look before still answers"
    );
    assert!(
        another_file(Ok(Some(own)), failed(), Ok(Some(own))),
        "the look at the session's own name fails"
    );
    assert!(
        another_file(Ok(Some(own)), Ok(None), Ok(Some(own))),
        "none under the session's own name"
    );
}

// A second link gives one file two names, as a folding volume does,
// and a file of two names is no session's own: each side of the
// pair is held to the one link, whichever stamp is asked of which.
#[test]
fn a_second_name_for_the_file_makes_no_look_the_sessions_own() {
    let (dir, alone, _other) = two_files();
    fs::hard_link(dir.path().join("own.json"), dir.path().join("linked.json")).expect("linked");
    let look = |name: &str| (stamp_at(&dir.path().join(name)).expect("looked at")).expect("there");
    let (named, linked) = (look("own.json"), look("linked.json"));

    for (this, that, what) in [
        (alone, named, "one link, then two"),
        (named, alone, "two links, then one"),
        (named, linked, "two links, under each name"),
        (named, named, "two links, the one name asked twice"),
    ] {
        assert!(!this.same_file(&that), "{what}");
    }
    assert!(
        another_file(Ok(Some(linked)), Ok(Some(named)), Ok(Some(linked))),
        "the link laid before the looks"
    );
    assert!(
        another_file(Ok(Some(alone)), Ok(Some(named)), Ok(Some(linked))),
        "the link laid after the look before"
    );
    assert!(
        another_file(Ok(Some(linked)), Ok(Some(named)), Ok(Some(alone))),
        "the link taken away before the look after"
    );
}
