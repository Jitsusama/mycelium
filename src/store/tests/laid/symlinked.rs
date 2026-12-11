//! A symbolic link under a session's own name, in a presence
//! folder of the account's alone, to a presence file in that
//! folder that names a machine and that session, under another
//! name.
//!
//! Not run here: a closed folder, a link that leads out of the
//! folder, and a link laid between the store's looks.

use super::misnamed::{alone, carried, sessions_of};
use super::*;

#[test]
fn a_symlink_under_a_sessions_own_name_gives_a_misnamed_presence_no_session() {
    let (_dir, store, presence) = alone();
    lay_as(&presence, "copy.json", &carried("stray"), 0o644);
    std::os::unix::fs::symlink("copy.json", presence.join("stray.json")).expect("a link");

    assert!(
        sessions_of(&store).is_empty(),
        "read under neither name: {:?}",
        sessions_of(&store)
    );

    fs::remove_file(presence.join("stray.json")).expect("the link gone");
    lay_as(&presence, "stray.json", &carried("stray"), 0o644);
    assert_eq!(
        sessions_of(&store),
        ["stray"],
        "a plain file under that name is read, once"
    );
}
