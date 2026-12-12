//! What a machine's name may be ([`names_a_machine`]), held by
//! itself: every other case of it reaches the rule through a take's
//! word or a reading's sentence.

use crate::node::demand::{MOST_NAME_BYTES, names_a_machine};

// Our council on the name rule's move to a file of its own (000303,
// 11 December 2026): the cases that named it went with the reader
// of a pack loop's file, and with an empty name let through, or an
// underscore refused, every case left passed.
#[test]
fn a_machines_name_is_ascii_letters_digits_dash_dot_and_underscore_to_its_most() {
    let most = "a".repeat(MOST_NAME_BYTES);
    let names = ["t", "Wren9", "os_prey.local-2", "_", "-", "."];
    for name in names.into_iter().chain([most.as_str()]) {
        assert!(names_a_machine(name), "a machine's name: {name:?}");
    }
    let past = "a".repeat(MOST_NAME_BYTES + 1);
    let no_names = ["", "os prey", "os/prey", "wren,osprey", "t\u{e9}rn"];
    for name in no_names.into_iter().chain(["os\u{7}prey", past.as_str()]) {
        assert!(!names_a_machine(name), "no machine's name: {name:?}");
    }
}
