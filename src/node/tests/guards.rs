//! The tests of what a node says it guards. A process that judges a
//! machine apart from its node, as the end of a link the node didn't
//! start and a command do, asks the node which networks it was
//! started to guard, and the node answers with them as it was given
//! them.

use super::shown_alone::home_given;
use super::*;

/// Has `given` started to guard `networks`, in that order.
fn guards(given: &mut Given, networks: &[&str]) {
    let networks = networks.iter().map(|&one| one.to_owned()).collect();
    given.guards = Guarded::started_with(networks);
}

/// What skiff's node, started to guard `networks`, answers at its
/// socket to the line a client writes as `{"Guarded": {}}`.
async fn guarded_said(networks: &[&str]) -> Value {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (skiff, _rooms) = home_given(dir.path(), &store, &[], &[], |given| {
        guards(given, networks);
    });
    skiff.answers("{\"Guarded\": {}}").await
}

// A lead's ruling of 11 December 2026: the node of whoever judges a
// machine says which networks are guarded, and the machine judged
// says only what it reaches. A process apart from the node has the
// word by this ask of its own node's socket.
#[tokio::test]
async fn a_node_says_the_networks_it_was_started_to_guard_in_the_order_given() {
    assert_eq!(
        guarded_said(&["moorage", "basin", "cove"]).await,
        json!({"Ok": {"Guarded": ["moorage", "basin", "cove"]}}),
        "as the node was given them, in that order and not sorted"
    );
}

#[tokio::test]
async fn a_node_started_to_guard_no_network_says_an_empty_list() {
    assert_eq!(
        guarded_said(&[]).await,
        json!({"Ok": {"Guarded": []}}),
        "an empty list, and no refusal"
    );
}

/// Whether a machine that reaches `network` is held to a worker's
/// rules by a judge handed, in turn: what a node started to guard
/// `moorage` says, what a node started to guard nothing says, that
/// no node stands behind it, and that its node gave no answer.
fn held(network: &str) -> [bool; 4] {
    [
        Guarded::started_with(vec!["moorage".to_owned()]),
        Guarded::started_with(Vec::new()),
        Guarded::of_no_node(),
        Guarded::asked(|_| None),
    ]
    .map(|guarded| guarded.holds(network))
}

// The first step of that ruling changes no judgement: the one name a
// judge held a machine to a worker's rules for is held whatever its
// node said or didn't, and no other name is, one the node was started
// to guard among them. Our council on the second cut of this change
// (000002 of 11 December 2026, F1 and F14): no case judged through
// no answer.
#[test]
fn the_one_name_is_held_whatever_a_node_said_and_no_other_name_is() {
    assert_eq!(
        held("aquifer"),
        [true; 4],
        "the one name: through a list, an empty list, no node and no answer"
    );
    assert_eq!(
        held("moorage"),
        [false; 4],
        "a name the first of them was started to guard, which judges nothing yet"
    );
    assert_eq!(held(""), [false; 4], "and no name at all");
}
