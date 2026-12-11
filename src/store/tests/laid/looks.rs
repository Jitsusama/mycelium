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
//! - no file at one of the two looks at the name: the other look
//!   answers, its session's own or another; none at both: another;
//! - a look the folder fails is read as no file at that look: at
//!   the name, the other look answers, and both failed is another;
//!   at the session's own name, as none there, it is another,
//!   whatever the name gives;
//! - one file stamped, then given a second name and stamped again:
//!   no two of those stamps are one entry, whichever is asked of
//!   which, and where the look at the session's own name saw the
//!   two names the rule answers another, whatever the name gave;
//! - a second name that look did not see, laid after it or taken
//!   away before it: the look at the name that saw the one name
//!   answers its session's own, as the rule stands, and two names
//!   at both looks at the name is another.
//!
//! No case here runs the three looks a store itself takes: which
//! name each asks, their order, and that the third is taken at
//! all. The rule's cases of a stamp that counts no link, which no
//! volume here gives a file, sit in `folder.rs`'s own tests, where
//! a count can be set by hand.

use std::io;

use super::*;
use crate::store::folder::{Stamp, stamp_at};
use crate::store::folders::another_file;

/// A folder holding the plain files `own.json` and `other.json`,
/// and the stamp of each, on a volume that counts the one link of
/// a plain file, as every case here needs.
fn two_files() -> (tempfile::TempDir, Stamp, Stamp) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let laid = |name: &str| {
        fs::write(dir.path().join(name), name).expect("laid");
        let stamp = (stamp_at(&dir.path().join(name)).expect("looked at")).expect("there");
        assert!(
            stamp.same_file(&stamp),
            "this volume counts one link for a plain file"
        );
        stamp
    };
    let (own, other) = (laid("own.json"), laid("other.json"));
    (dir, own, other)
}

/// A look the folder fails.
fn failed() -> io::Result<Option<Stamp>> {
    Err(io::Error::other("the folder fails the look"))
}

// The look before alone is enough though the look after gives
// another file: a presence written whole between the looks is
// still found, which is the rule's leave and no slip of it.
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
    let (_dir, own, other) = two_files();

    assert!(
        !another_file(Ok(None), Ok(Some(own)), Ok(Some(own))),
        "none before, the session's own after"
    );
    assert!(
        !another_file(Ok(Some(own)), Ok(Some(own)), Ok(None)),
        "the session's own before, none after"
    );
    assert!(
        another_file(Ok(None), Ok(Some(own)), Ok(Some(other))),
        "none before, another file after"
    );
    assert!(
        another_file(Ok(Some(other)), Ok(Some(own)), Ok(None)),
        "another file before, none after"
    );
    assert!(
        another_file(Ok(None), Ok(Some(own)), Ok(None)),
        "none at either"
    );
}

#[test]
fn a_look_the_folder_fails_is_read_as_no_file_at_that_look() {
    let (_dir, own, other) = two_files();

    assert!(
        another_file(failed(), Ok(Some(own)), failed()),
        "both looks at the name fail"
    );
    assert!(
        !another_file(failed(), Ok(Some(own)), Ok(Some(own))),
        "the look after still answers its session's own"
    );
    assert!(
        !another_file(Ok(Some(own)), Ok(Some(own)), failed()),
        "the look before still answers its session's own"
    );
    assert!(
        another_file(failed(), Ok(Some(own)), Ok(Some(other))),
        "the look after still answers another"
    );
    assert!(
        another_file(Ok(Some(other)), Ok(Some(own)), failed()),
        "the look before still answers another"
    );
    for at_name in [own, other] {
        assert!(
            another_file(Ok(Some(at_name)), failed(), Ok(Some(at_name))),
            "the look at the session's own name fails"
        );
        assert!(
            another_file(Ok(Some(at_name)), Ok(None), Ok(Some(at_name))),
            "none under the session's own name"
        );
    }
}

/// The stamp of `own.json` while it had the one name, and its
/// stamp once it has a second, which is its stamp under either.
fn one_name_then_two() -> (tempfile::TempDir, Stamp, Stamp) {
    let (dir, alone, _other) = two_files();
    fs::hard_link(dir.path().join("own.json"), dir.path().join("linked.json")).expect("linked");
    let named = (stamp_at(&dir.path().join("own.json")).expect("looked at")).expect("there");
    (dir, alone, named)
}

// A second link gives one file two names, as a folding volume does,
// and a file seen with two names is no session's own: each side of
// the pair is held to the one link, whichever stamp is asked of
// which, so the look at the session's own name that saw the two
// decides alone.
#[test]
fn a_file_seen_with_two_names_at_its_sessions_own_name_is_another_file() {
    let (_dir, alone, named) = one_name_then_two();

    for (this, that, what) in [
        (alone, named, "one name, then two"),
        (named, alone, "two names, then one"),
        (named, named, "two names on both sides"),
    ] {
        assert!(!this.same_file(&that), "{what}");
    }
    for (first, again, what) in [
        (named, named, "the second name there at every look"),
        (alone, named, "laid after the look before"),
        (named, alone, "taken away before the look after"),
        (alone, alone, "there at the session's own look alone"),
    ] {
        assert!(
            another_file(Ok(Some(first)), Ok(Some(named)), Ok(Some(again))),
            "{what}"
        );
    }
}

// What the rule answers as it stands where the look at the
// session's own name saw the one name: a second name laid after
// that look, or taken away before it, is seen by one look at the
// name alone, and the other answers.
#[test]
fn a_second_name_the_look_at_the_sessions_own_name_does_not_see_is_left_to_the_other_looks() {
    let (_dir, alone, named) = one_name_then_two();

    assert!(
        !another_file(Ok(Some(alone)), Ok(Some(alone)), Ok(Some(named))),
        "laid after the look at the session's own name: the look before answers"
    );
    assert!(
        !another_file(Ok(Some(named)), Ok(Some(alone)), Ok(Some(alone))),
        "taken away before the look at the session's own name: the look after answers"
    );
    assert!(
        another_file(Ok(Some(named)), Ok(Some(alone)), Ok(Some(named))),
        "two names at both looks at the name"
    );
}
