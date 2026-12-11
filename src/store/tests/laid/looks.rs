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
//! - a look the folder fails at the name, one made up or the one a
//!   link laid in the folder gets, is read as no file there: the
//!   other look answers, and both failed is another;
//! - no file, or either failed look, at the session's own name:
//!   another, whether the name gives the session's own file,
//!   another, none or a failed look;
//! - the session's own file written again in place between two
//!   looks, its length moved: still the one entry, and its
//!   session's own;
//! - one file stamped, then given a second link and stamped under
//!   each name: the two later stamps are one stamp, which counts
//!   two links and is one entry with no stamp, itself included;
//!   where the look at the session's own name counted the two
//!   links the rule answers another, whichever of the stamps the
//!   name gave;
//! - a second link that look did not count, laid after it or taken
//!   away before it: the look at the name that counted the one
//!   link answers its session's own, as the rule stands, and two
//!   links counted at both looks at the name is another.
//!
//! These cases open no store. `misnamed.rs` runs a store's own
//! three looks, on a folder that stands still between them; that
//! the look after may differ from the look before, and that it is
//! taken at all, no case shows through a store. The rule's cases
//! of a stamp that counts no link, which no volume here gives a
//! file, sit in `folder.rs`'s own tests, where a count can be set
//! by hand.

use std::io;
use std::path::Path;

use super::*;
use crate::store::folder::{Stamp, stamp_at};
use crate::store::folders::another_file;

/// A look as a case hands it to the rule, asked anew each time.
type Look<'a> = &'a dyn Fn() -> io::Result<Option<Stamp>>;

/// The stamp of the plain file `name` in `dir`.
fn look(dir: &Path, name: &str) -> Stamp {
    (stamp_at(&dir.join(name)).expect("looked at")).expect("there")
}

/// A folder holding the plain files `own.json` and `other.json`,
/// and the stamp of each, on a volume that counts the one link of
/// a plain file, as every case here needs.
fn two_files() -> (tempfile::TempDir, Stamp, Stamp) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let laid = |name: &str| {
        fs::write(dir.path().join(name), name).expect("laid");
        let stamp = look(dir.path(), name);
        assert!(
            stamp.same_file(&stamp),
            "this volume counts one link for a plain file"
        );
        stamp
    };
    let (own, other) = (laid("own.json"), laid("other.json"));
    (dir, own, other)
}

/// A look the folder fails, made up.
fn failed() -> io::Result<Option<Stamp>> {
    Err(io::Error::other("the folder fails the look"))
}

/// A look the folder fails in truth: one at a link laid in `dir`,
/// which a stamp refuses as no plain file.
fn at_a_link(dir: &Path) -> io::Result<Option<Stamp>> {
    let link = dir.join("link.json");
    if fs::symlink_metadata(&link).is_err() {
        std::os::unix::fs::symlink("own.json", &link).expect("a link laid");
    }
    let refused = stamp_at(&link);
    assert!(refused.is_err(), "a look at a link fails: {refused:?}");
    refused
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
fn a_look_the_folder_fails_at_the_name_is_read_as_no_file_there() {
    let (dir, own, other) = two_files();
    let real = || at_a_link(dir.path());
    let kinds: [(&str, Look<'_>); 2] =
        [("a made-up failure", &failed), ("a look at a link", &real)];

    for (kind, fails) in kinds {
        assert!(
            another_file(fails(), Ok(Some(own)), fails()),
            "{kind} at both looks at the name"
        );
        assert!(
            !another_file(fails(), Ok(Some(own)), Ok(Some(own))),
            "{kind} before: the look after still answers its session's own"
        );
        assert!(
            !another_file(Ok(Some(own)), Ok(Some(own)), fails()),
            "{kind} after: the look before still answers its session's own"
        );
        assert!(
            another_file(fails(), Ok(Some(own)), Ok(Some(other))),
            "{kind} before: the look after still answers another"
        );
        assert!(
            another_file(Ok(Some(other)), Ok(Some(own)), fails()),
            "{kind} after: the look before still answers another"
        );
    }
}

#[test]
fn nothing_or_a_failed_look_at_the_sessions_own_name_is_another_file() {
    let (dir, own, other) = two_files();
    let real = || at_a_link(dir.path());
    let none = || Ok(None);
    let at_own: [(&str, Look<'_>); 3] = [
        ("no file", &none),
        ("a made-up failure", &failed),
        ("a look at a link", &real),
    ];
    let the_own = || Ok(Some(own));
    let the_other = || Ok(Some(other));
    let at_name: [(&str, Look<'_>); 5] = [
        ("the session's own file", &the_own),
        ("another file", &the_other),
        ("no file", &none),
        ("a made-up failure", &failed),
        ("a look at a link", &real),
    ];

    for (there, own_look) in at_own {
        for (given, name_look) in at_name {
            assert!(
                another_file(name_look(), own_look(), name_look()),
                "{there} at the session's own name, {given} at the name"
            );
        }
    }
}

// The rule asks whether two looks gave one entry, not one stamp: a
// file written again in place keeps its inode and its one link, and
// its length, with whatever else of its stamp, moves.
#[test]
fn a_file_written_again_in_place_between_two_looks_is_still_the_one_entry() {
    let (dir, own, _other) = two_files();
    fs::write(dir.path().join("own.json"), "written again, and longer").expect("written again");
    let later = look(dir.path(), "own.json");

    assert!(later != own, "the stamp moved, by its length at the least");
    assert!(
        later.same_file(&own),
        "the later look, asked of the earlier"
    );
    assert!(
        own.same_file(&later),
        "the earlier look, asked of the later"
    );
    assert!(
        !another_file(Ok(Some(own)), Ok(Some(later)), Ok(None)),
        "written again after the look before"
    );
    assert!(
        !another_file(Ok(None), Ok(Some(own)), Ok(Some(later))),
        "written again after the look at the session's own name"
    );
}

/// A folder where `own.json` was given the second name
/// `linked.json`: the stamp of `own.json` while it had the one
/// link, and its stamp once it has two, which is the stamp of
/// `linked.json` too, on a volume that counts the second link.
fn one_link_then_two() -> (tempfile::TempDir, Stamp, Stamp) {
    let (dir, alone, _other) = two_files();
    fs::hard_link(dir.path().join("own.json"), dir.path().join("linked.json")).expect("linked");
    let named = look(dir.path(), "own.json");
    assert!(
        named == look(dir.path(), "linked.json"),
        "one file gives one stamp under either of its names"
    );
    assert!(
        !named.same_file(&named),
        "this volume counts the second link"
    );
    (dir, alone, named)
}

// A second link is a second entry for the one file. It is not the
// answer a volume that folds its names gives, which is one entry,
// counting its one link, under either name. A stamp that counts
// two links is one entry with no stamp, so the look at the
// session's own name that counted the two decides alone.
#[test]
fn a_file_counted_two_links_at_its_sessions_own_name_is_another_file() {
    let (_dir, alone, named) = one_link_then_two();

    for (this, that, what) in [
        (alone, named, "one link, then two"),
        (named, alone, "two links, then one"),
        (named, named, "two links on both sides"),
    ] {
        assert!(!this.same_file(&that), "{what}");
    }
    for (first, again, what) in [
        (named, named, "the second link counted at every look"),
        (alone, named, "laid after the look before"),
        (named, alone, "taken away before the look after"),
        (alone, alone, "counted at the session's own look alone"),
    ] {
        assert!(
            another_file(Ok(Some(first)), Ok(Some(named)), Ok(Some(again))),
            "{what}"
        );
    }
}

// What the rule answers as it stands where the look at the
// session's own name counted the one link: a second link laid
// after that look, or taken away before it, is counted by one look
// at the name alone, and the other answers.
#[test]
fn a_second_link_the_look_at_the_sessions_own_name_does_not_count_is_left_to_the_other_looks() {
    let (dir, alone, named) = one_link_then_two();

    assert!(
        !another_file(Ok(Some(alone)), Ok(Some(alone)), Ok(Some(named))),
        "laid after the look at the session's own name: the look before answers"
    );
    assert!(
        another_file(Ok(Some(named)), Ok(Some(alone)), Ok(Some(named))),
        "two links counted at both looks at the name"
    );

    fs::remove_file(dir.path().join("linked.json")).expect("the second name taken away");
    let after = look(dir.path(), "own.json");
    assert!(
        after.same_file(&alone),
        "the one link again, as before the second"
    );
    assert!(
        !another_file(Ok(Some(named)), Ok(Some(after)), Ok(Some(after))),
        "taken away before the look at the session's own name: the look after answers"
    );
}
