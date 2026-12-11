//! A make the book holds from before the node started, under a name
//! the node links, whose time is up as the start reads the book:
//! the start lets it go, and says and books as why what it read,
//! that the make's time was up as it found it in its book.
//! `copies_ended.rs` holds the like of a make under the name of the
//! machine that keeps copies.
//!
//! The row of our own review of that change (10 December 2026): this
//! start still gave as why that the time was up while its node was
//! down, which it never read.
//!
//! Not run here: a make whose time ran out with the node up, which
//! the book shows a start no differently; and a book that can't be
//! written.

use super::made_as_copies::{LENDER, book_in};
use super::*;

/// What a start gives as why of a make whose time was up.
const AS_FOUND: &str = "its time was up as this node found it in its book";

/// A book in `dir` that holds osprey, made an hour past its time,
/// started over as a node told of no machine that keeps copies
/// starts.
fn started_over_osprey_past_its_time(dir: &Path) -> Book {
    let book = book_in(dir);
    let earlier = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(1);
    book.made(&made_by(LENDER, "osprey", earlier))
        .expect("the make is kept");
    let (to_dial, _dialled) = mpsc::unbounded_channel();
    redial_standing(&book, &[LENDER.to_owned()], &Memory::default(), &to_dial);
    book
}

#[test]
fn a_start_says_of_a_make_past_its_time_what_it_read_and_not_that_its_node_was_down() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let book = started_over_osprey_past_its_time(dir.path());

    let said = crate::lines::said();
    let let_go: Vec<&String> = said
        .iter()
        .filter(|line| line.contains("was let go"))
        .collect();
    assert_eq!(
        let_go,
        [&format!("osprey was let go: {AS_FOUND}")],
        "the one line of a letting go, whole: {said:?}"
    );
    assert!(
        !said.iter().any(|line| line.contains("node was down")),
        "and no line says a node was down: {said:?}"
    );
    assert!(
        book.standing().expect("the book reads").made.is_empty(),
        "which the book says"
    );
}

#[test]
fn the_book_keeps_as_why_of_a_make_past_its_time_what_the_start_read() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    started_over_osprey_past_its_time(dir.path());

    let kept = fs::read_to_string(dir.path().join("made.jsonl")).expect("the book reads");
    let last: Value = serde_json::from_str(kept.lines().last().expect("a line")).expect("a record");
    assert_eq!(
        last["released"]["machine"], "osprey",
        "the book's last line is of that make: {last}"
    );
    assert_eq!(
        last["released"]["why"], AS_FOUND,
        "and gives as why what the start read: {last}"
    );
}
