//! Where a session its node still lists comes back after its carry
//! failed, by what its carry's line keeps of the folder it ran in.

use super::begins_again::booked_last;
use super::carry_failed::{carried_on_listed_keeping, carry_fails, given_and_held};
use super::stop_let_go::{eases, listed, paced_at_its_start};
use super::*;

// Our council on the case of a paced carry's listed session
// (000304, 11 December 2026, `stop_let_go.rs`): its folder is said
// twice, by the presence and by the carry's line, so it can't tell
// which the node read. A line kept before 10 December 2026 keeps
// no folder (the one laid here keeps no fence either, as one kept
// before 8 December): the start that brings the session back
// names none, the row skiff lists gives the one its presence says,
// and the resume begins there all the same. Our council on this
// case (000305, 11 December 2026): it never read that skiff lists the
// row it rests on, so a row no longer listed would have read as a
// wrong folder; and it is the one road where an agent's reopening
// may leave its fence behind, for another machine on looser
// ground, and it read no fence. This machine is its own, so the
// fence the agent asking declares is kept. Our council on that
// (000306): a resume whose holder ran out its wait, after it was
// given its words, read the same as one that held, the book's line
// saying which session it resumes before the start is tried; so
// each case here reads that the book says no failure of it.
#[tokio::test]
async fn a_listed_session_whose_carrys_line_keeps_no_folder_is_resumed_where_its_presence_says() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let row = carried_on_listed_keeping(dir.path(), "node@skiff", &json!({}));
    let (skiff, session, began) = eases(dir.path(), row);
    assert_eq!(
        listed(&skiff),
        Some(record::State::Ended),
        "skiff lists HARBOR's session as ended, its presence outlasting it"
    );
    assert_eq!(
        skiff.back_start("s-harbour").folder,
        None,
        "the start that brings it back names no folder, its carry's line keeping none"
    );
    let why = "pi-carry failed: the snapshot was refused";
    let failing = carry_fails(&skiff, (&session, began), "node@skiff", ("push", why));
    let (given, _let_go) = given_and_held(dir.path(), Box::pin(failing)).await;
    assert!(
        given.ends_with(&["pi", "--session", "s-harbour"].map(str::to_owned)),
        "its holder is given pi's resume of the session: {given:?}"
    );
    let harbour = dir.path().join("harbour");
    assert_eq!(
        Path::new(given_after(&given, "--folder")),
        harbour,
        "in the folder its presence says it ran in: {given:?}"
    );
    assert!(
        given_after(&given, "--within").contains("\"PI_SANDBOX=fence\""),
        "within the fence the agent asking declares, none left behind: {given:?}"
    );
    let back = booked_last(dir.path());
    assert_eq!(
        (&back["resumes"], &back["reopens"]),
        (&json!("s-harbour"), &json!("s-harbour")),
        "booked as that session's resume, reopening the row skiff lists: {back}"
    );
    assert_eq!(
        (&back["failed"], &back["refused"]),
        (&Value::Null, &Value::Null),
        "and the start held: the book says neither that it failed nor was refused: {back}"
    );
}

// Our council on the case above (000305, 11 December 2026): once
// the paced case's line kept a folder, no case ran a listed session
// whose line keeps none past the limits. Agents started their most
// this hour and the carry's own start is paced, as in that case:
// the start that brings the session back names no folder, takes the
// one its presence says, and is booked as the session's own resume,
// which the limits refuse none of.
#[tokio::test]
async fn a_paced_starts_listed_session_is_resumed_where_its_presence_says_past_the_limits() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let row = carried_on_listed_keeping(dir.path(), "node@skiff", &json!({}));
    let (skiff, session, began) = eases(dir.path(), row);
    assert_eq!(
        listed(&skiff),
        Some(record::State::Ended),
        "skiff lists HARBOR's session as ended, its presence outlasting it"
    );
    let why = paced_at_its_start(&skiff).await;
    let failing = carry_fails(&skiff, (&session, began), "node@skiff", ("start", &why));
    let (given, _let_go) = given_and_held(dir.path(), Box::pin(failing)).await;
    assert!(
        given.ends_with(&["pi", "--session", "s-harbour"].map(str::to_owned)),
        "its holder is given pi's resume of the session: {given:?}"
    );
    assert_eq!(
        Path::new(given_after(&given, "--folder")),
        dir.path().join("harbour"),
        "in the folder its presence says it ran in: {given:?}"
    );
    let back = booked_last(dir.path());
    assert_eq!(
        (&back["resumes"], &back["reopens"], &back["refused"]),
        (&json!("s-harbour"), &json!("s-harbour"), &Value::Null),
        "booked as that session's resume of the listed row, which no limit refused: {back}"
    );
    assert_eq!(
        back["failed"],
        Value::Null,
        "and the start held: the book says nothing of its failing: {back}"
    );
}

// Our council on the same (000305): no case laid a line and a
// presence that name different folders, so which the node goes by
// was held by nothing. The line's is the one the start names, and
// the presence's fills in only where the start names none: the
// resume is given in the line's folder, and is still booked as the
// session's resume, reopening the row skiff lists.
#[tokio::test]
async fn a_listed_session_is_resumed_in_the_folder_its_carrys_line_keeps_over_its_presences() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let lane = dir.path().join("lane");
    fs::create_dir(&lane).expect("the folder the line keeps");
    let row = carried_on_listed_keeping(dir.path(), "node@skiff", &json!({"folder": lane}));
    let (skiff, session, began) = eases(dir.path(), row);
    assert_eq!(
        listed(&skiff),
        Some(record::State::Ended),
        "skiff lists HARBOR's session as ended, its presence saying another folder"
    );
    assert_eq!(
        skiff.back_start("s-harbour").folder.as_deref(),
        Some(lane.as_path()),
        "the start that brings it back names the folder its carry's line keeps"
    );
    let why = "pi-carry failed: the snapshot was refused";
    let failing = carry_fails(&skiff, (&session, began), "node@skiff", ("push", why));
    let (given, _let_go) = given_and_held(dir.path(), Box::pin(failing)).await;
    assert!(
        given.ends_with(&["pi", "--session", "s-harbour"].map(str::to_owned)),
        "its holder is given pi's resume of the session: {given:?}"
    );
    assert_eq!(
        Path::new(given_after(&given, "--folder")),
        lane,
        "in the folder its carry's line keeps, not the one its presence says: {given:?}"
    );
    let back = booked_last(dir.path());
    assert_eq!(
        (&back["resumes"], &back["reopens"]),
        (&json!("s-harbour"), &json!("s-harbour")),
        "booked as that session's resume, reopening the row skiff lists: {back}"
    );
    assert_eq!(
        (&back["failed"], &back["refused"]),
        (&Value::Null, &Value::Null),
        "and the start held: the book says neither that it failed nor was refused: {back}"
    );
}
