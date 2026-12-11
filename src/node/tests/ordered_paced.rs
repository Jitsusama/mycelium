//! An agent's order of a session's carry once that session's carries
//! from here failed their most this hour.
//!
//! A carry that fails with nothing started closes its session, and
//! its node starts it again where it was: a start the limits on new
//! work leave uncounted, since it is that session's own resume. An
//! agent could order the same carry again at once, and nothing
//! counted how often. This holds the node's own judging of an
//! orchestrator's order and of a session's own carry to the count,
//! over its socket as a command asks it. The person's carry comes
//! by neither, and nothing here holds it.

use super::ordered_stopped::{steward_orders, told_harbour};
use super::told_ordered::{claimed, refuses, told_at};
use super::*;

/// Where skiff's node on `socket` keeps its carries.
fn carries_of(socket: &Path) -> PathBuf {
    socket.with_file_name("carries.jsonl")
}

/// Keeps in skiff's record a carry of HARBOR's session to tern that
/// the steward ordered `minutes` ago and, where `failed`, that the
/// node kept as failed at its start and told of: as it keeps each,
/// by its own lines.
fn carried_before(socket: &Path, minutes: i64, failed: bool) {
    carried_from(socket, ("s-harbour", "skiff"), minutes, failed);
}

/// As [`carried_before`], of `session` from `machine`.
fn carried_from(socket: &Path, (session, machine): (&str, &str), minutes: i64, failed: bool) {
    let at = jiff::Timestamp::now() - jiff::SignedDuration::from_mins(minutes);
    let carry = json!({"at": at.to_string(), "by": "KESTRL", "session": session,
                       "address": "HARBOR", "quest": "QEST-20261115-HARBOR",
                       "from": machine, "to": "tern", "why": "skiff is short of memory",
                       "fence": "strict", "ran": "strict"});
    let mut lines = vec![carry];
    if failed {
        let id = format!("{session}:{at}");
        let why = "HARBOR didn't start on tern: tern has no room for it";
        lines.push(kept::failure(&id, ("start", why), None, at));
        lines.push(kept::told_failed(&id, at));
    }
    for line in lines {
        ordered::keep(&carries_of(socket), &line).expect("the line is kept");
    }
}

/// The lines skiff's record keeps of a carry failing.
fn failures_kept(socket: &Path) -> usize {
    let kept = fs::read_to_string(carries_of(socket)).unwrap_or_default();
    (kept.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line.get("failed").is_some() && line.get("session").is_none())
        .count()
}

/// What skiff's node answers HARBOR's session asking its own carry
/// to tern, asked as that session's process.
async fn harbour_asks_its_own(socket: &Path) -> Reply {
    asks_below(socket, P7003);
    let steer = json!({"act": "self-carry", "to": "tern",
                       "why": "skiff is short of memory"});
    let address = "harbor".to_owned();
    let proven = false;
    ask(
        socket.to_path_buf(),
        Request::Steer {
            address,
            steer,
            proven,
        },
    )
    .await
}

/// Whether `why` refuses a carry of HARBOR's for its failures this
/// hour, saying when to ask again as the limits pacing agents do.
fn paced_for_its_failures(why: &str) -> bool {
    why.contains("HARBOR's carry from skiff failed 3 times within the hour")
        && why.contains("so it isn't carried and still runs here; there is room again in ")
        && why.ends_with(starts::PACED_FOR_AN_AGENT)
}

// A known wrong the node's owner named (11 December 2026): since a
// node books its own return of a session as that session's resume,
// nothing bounded how often one session's carry could be ordered and
// fail in an hour. With three of its carries from here failed in the
// hour, an orchestrator's next order is refused in the words the
// limits pace agents in, its session told nothing and kept in no
// carry, so it runs on where it is.
#[tokio::test]
async fn an_order_is_refused_once_three_of_its_sessions_carries_failed_this_hour() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (socket, places, _held) = claimed(dir.path(), &store).await;
    for minutes in [50, 30, 10] {
        carried_before(&socket, minutes, true);
    }
    let before = fs::read_to_string(carries_of(&socket)).expect("its record reads");
    let said = steward_orders(&socket).await;
    let told = told_harbour(&socket);
    if said.is_ok() {
        // Carried on where it should have been refused: its session
        // refuses, so that carry ends and this test with it, rather
        // than waiting out the hours a carry may take.
        refuses(&places);
        told_at(&store, &places, 1).await;
    }
    let why = said.expect_err("refused for its failures");
    assert!(
        paced_for_its_failures(&why),
        "in the words the limits pace agents in, naming its session: {why}"
    );
    assert_eq!(told, 0, "its session is told nothing");
    assert_eq!(
        fs::read_to_string(carries_of(&socket)).ok(),
        Some(before),
        "and is kept in no carry"
    );
}

// Only what failed within the hour counts, by when each was ordered,
// and only this session's carries from this machine. Two failed in
// the hour, beside two that failed before it, two in it that didn't
// fail, one dated ahead of this machine's clock, one of another
// session and one of this session from another machine, leave the
// order carried on. Its session then refuses that carry, which the
// node keeps as failed as any is: the third in the hour, so the
// next order is refused.
#[tokio::test]
async fn an_order_is_carried_on_until_a_third_carry_fails_within_the_hour() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (socket, places, _held) = claimed(dir.path(), &store).await;
    for (minutes, failed) in [
        (70, true),
        (61, true),
        (40, true),
        (20, true),
        (15, false),
        (5, false),
        (-5, true),
    ] {
        carried_before(&socket, minutes, failed);
    }
    carried_from(&socket, ("s-ferry", "skiff"), 25, true);
    carried_from(&socket, ("s-harbour", "osprey"), 35, true);
    let said = steward_orders(&socket).await;
    assert!(
        matches!(
            said,
            Ok(Response::Steered {
                carries_on: true,
                ..
            })
        ),
        "two of its own from here failed within the hour, so the order is carried on: {said:?}"
    );
    refuses(&places);
    assert_eq!(
        told_at(&store, &places, 1).await,
        ["peer.wcjqsg"],
        "its session refuses, and how it ended is told its orderer"
    );
    assert_eq!(
        failures_kept(&socket),
        8,
        "the node keeps the refused carry as failed beside the seven laid"
    );
    let again = steward_orders(&socket).await;
    let why = again.expect_err("refused for its failures");
    assert!(
        paced_for_its_failures(&why),
        "the third within the hour, so the next order waits: {why}"
    );
    assert_eq!(told_harbour(&socket), 1, "its session told the once");
}

// A session's own carry is an agent's too, whatever fence it runs
// in, and is refused alike.
#[tokio::test]
async fn a_sessions_own_carry_is_refused_once_three_of_its_carries_failed_this_hour() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (socket, _places, _held) = claimed(dir.path(), &store).await;
    for minutes in [50, 30, 10] {
        carried_before(&socket, minutes, true);
    }
    let before = fs::read_to_string(carries_of(&socket)).expect("its record reads");
    let why = (harbour_asks_its_own(&socket).await).expect_err("refused for its failures");
    assert!(
        paced_for_its_failures(&why),
        "in the words the limits pace agents in: {why}"
    );
    assert_eq!(told_harbour(&socket), 0, "its session is told nothing");
    assert_eq!(
        fs::read_to_string(carries_of(&socket)).ok(),
        Some(before),
        "and is kept in no carry"
    );
}
