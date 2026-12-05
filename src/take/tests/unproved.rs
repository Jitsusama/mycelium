//! A build that stands unproved: tried again whenever it is taken,
//! until a trial passes, whatever was taken meanwhile.

use std::sync::atomic::Ordering;

use super::proving::{beside, restarted_on};
use super::started::Started;
use super::*;

/// What follows why a build tried again should have been pointed
/// back, where it was the build before that trial too.
const NONE_BEFORE: &str =
    "; it was the build before this trial too, so there is no build to point back to";

/// A build its link named before its trial too, as its start tries
/// it again, held by both of nix's roots, as a take of the build a
/// link names already leaves it (round 000030: U2, U12): where it
/// stands, the build and its trial.
fn tried_again(name: &str) -> (Stood, PathBuf, pointed::Was) {
    let mut tern = stood();
    let path = tern.build(name, true);
    std::os::unix::fs::symlink(&path, tern.links().join(pointed::LINK)).expect("its link");
    for root in [pointed::BEFORE, pointed::TAKEN] {
        std::os::unix::fs::symlink(&path, tern.links().join(root)).expect("held by nix");
    }
    pointed::point(&tern.given.links, &path, None, false).expect("its link is pointed");
    tern.given.runs = path.join("bin/mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its start tries it again");
    };
    (tern, path, was)
}

// That a build stands unproved was said by the `taken` fact alone,
// which holds one ending: whatever was taken since wrote over it, and
// the build, taken again, answered that it took with no trial (round
// 000012 on #1012: F1, F8, F14, F20).
#[tokio::test]
async fn a_build_that_stands_unproved_is_tried_again_whatever_was_taken_since() {
    let (mut tern, _, path) = restarted_on("vvv-mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its first start proves it");
    };
    // A folder that holds something sits where a new link is made.
    let stuck = tern.given.links.join(".mycelium.new");
    std::fs::create_dir_all(stuck.join("kept")).expect("a folder in the way");
    let health = async { Err("no node answers at work.sock".to_owned()) };
    let taken = started::settle(&tern.given, &was, health).await;
    assert_eq!(taken.ended, "unproved", "it stands unproved");
    std::fs::remove_dir_all(&stuck).expect("what was in the way goes");

    // Another build taken since fails its health and is pointed back
    // to it, so the fact says how that one ended.
    let other = tern.build("www-mycelium", true);
    let said = here(&tern.given, &mycelium_at(&other)).await;
    assert_eq!(said.expect("it is taken")["ended"], "restarting");
    tern.given.runs = other.join("bin/mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its start proves the other");
    };
    tern.given.taking.notify_one();
    let health = async { Err("no node answers at work.sock".to_owned()) };
    let taken = started::settle(&tern.given, &was, health).await;
    assert_eq!(taken.ended, "pointed back", "the other is pointed back");
    assert_eq!(tern.linked(), Some(path.clone()), "to the build unproved");
    tern.given.runs = path.join("bin/mycelium");
    // And a harness taken since, whose ending is the fact now.
    let harness = Take {
        kind: Kind::Harness,
        path: tern.path("xxx-harness"),
    };
    keep(&tern.given.kept, &Taken::now(&harness, TOOK, None));

    let said = here(&tern.given, &mycelium_at(&path)).await;
    assert_eq!(
        said.expect("it is taken")["ended"],
        "restarting",
        "a build that stands unproved is tried again, whatever the fact says since"
    );
    // Tried again and failing again, it stands unproved still, with
    // no build before it to point back to (round 000019: L18, L19).
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its start tries it again");
    };
    tern.given.taking.notify_one();
    // What says it stands unproved is left as it stands, never taken
    // away to be written again (round 000021: P6, P9).
    let written = || {
        let said = std::fs::symlink_metadata(tern.links().join("mycelium.unproved"));
        said.and_then(|said| said.modified()).ok()
    };
    let first = written();
    assert!(first.is_some(), "it is said to stand unproved");
    let health = async { Err("no node answers at work.sock".to_owned()) };
    let taken = started::settle(&tern.given, &was, health).await;
    let why = format!("its health failed: no node answers at work.sock{NONE_BEFORE}");
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("unproved", Some(why.as_str())),
        "failing again it stands unproved still, and says what it could be pointed back to"
    );
    assert_eq!(written(), first, "what said so is left as it was written");
    keep(&tern.given.kept, &Taken::now(&harness, TOOK, None));
    let said = here(&tern.given, &mycelium_at(&path)).await;
    assert_eq!(
        said.expect("it is taken")["ended"],
        "restarting",
        "and is tried once more when taken after that"
    );
    // Tried again and its health passing, it is proved, and stands.
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its start proves it");
    };
    tern.given.taking.notify_one();
    let taken = started::settle(&tern.given, &was, async { Ok(()) }).await;
    assert_eq!(taken.ended, "took", "its health passed");
    let said = here(&tern.given, &mycelium_at(&path)).await;
    assert_eq!(
        said.expect("it is answered")["ended"],
        "took",
        "once proved it is tried no more"
    );
}

// A build tried again was pointed back to itself, which let go nix's
// root of it as of a build pointed back from, while its link named it
// still, and let its trial go before what says it stands unproved was
// written; and one taken where no link was, the build its node ran,
// was said to have been named by a link (round 000021: P1, P8, P10,
// P11, P13).
#[tokio::test]
async fn a_build_tried_again_that_fails_is_left_as_taken_and_held_by_nix_still() {
    let health = || async { Err("no node answers at work.sock".to_owned()) };
    let why = format!("its health failed: no node answers at work.sock{NONE_BEFORE}");
    let unproved = |tern: &Stood| std::fs::read_link(tern.links().join("mycelium.unproved")).ok();

    // One its link named before its trial too. Pointed back, it is
    // left whole: its trial stays for whoever asked, to let go once
    // the build is said to stand unproved, so a node stopped between
    // the two leaves a trial to say so (round 000030: U7).
    let (tern, path, was) = tried_again("ppp-mycelium");
    let roots = |tern: &Stood| {
        [pointed::BEFORE, pointed::TAKEN]
            .map(|root| std::fs::read_link(tern.links().join(root)).ok())
    };
    assert!(
        pointed::back(&tern.given.links, &was).is_ok(),
        "there is nowhere to point it back to"
    );
    assert!(
        beside(&tern, "mycelium.was") && unproved(&tern).is_none(),
        "its trial stays until it is said to stand unproved"
    );
    assert_eq!(
        roots(&tern),
        [Some(path.clone()), Some(path.clone())],
        "and both of nix's roots of it stay"
    );
    let taken = started::settle(&tern.given, &was, health()).await;
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("unproved", Some(why.as_str())),
        "it stands unproved"
    );
    assert_eq!(
        roots(&tern),
        [Some(path.clone()), Some(path.clone())],
        "nix holds the build its link names still, which was pointed back from nowhere"
    );
    assert_eq!(
        (tern.linked(), unproved(&tern)),
        (Some(path.clone()), Some(path)),
        "its link names it, and what is beside the link says it stands unproved"
    );
    assert!(
        !beside(&tern, "mycelium.was") && !beside(&tern, "mycelium.started"),
        "its trial is over"
    );
    assert_eq!(tern.restarts.load(Ordering::SeqCst), 0, "and none restarts");

    // One taken where no link was: the build its node ran, which
    // nix's root of the build taken alone holds.
    let mut tern = stood();
    let path = tern.build("qqq-mycelium", true);
    std::os::unix::fs::symlink(&path, tern.links().join(pointed::TAKEN)).expect("held by nix");
    pointed::point(&tern.given.links, &path, Some(&path), false).expect("its link is pointed");
    tern.given.runs = path.join("bin/mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its first start proves it");
    };
    let taken = started::settle(&tern.given, &was, health()).await;
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("unproved", Some(why.as_str())),
        "it stands unproved, and no link is said to have named it before"
    );
    assert_eq!(
        std::fs::read_link(tern.links().join(pointed::TAKEN)).ok(),
        Some(path.clone()),
        "nix holds it still, by the one root it has"
    );
    assert_eq!(
        (tern.linked(), unproved(&tern)),
        (Some(path.clone()), Some(path)),
        "its link names it, and what is beside the link says it stands unproved"
    );
    assert!(!beside(&tern, "mycelium.was"), "its trial is over");
}

/// What follows why a build tried again failed, where another hand
/// pointed its link away meanwhile.
const POINTED_AWAY: &str =
    "; its link was pointed away from it meanwhile, and is left as it was pointed";

/// Why each build here fails its health.
const NO_NODE: &str = "no node answers at work.sock";

// One tried again whose link another hand pointed away as it failed:
// the link is left as pointed, and neither its trial nor a root of it
// is (round 000027: T1, T6, T10, T15). A take of the build its link
// named had nix hold it as the build before too, and that root was
// left, holding a build nothing goes back to; and the case never said
// the build stood unproved, as one tried again does (round 000030:
// U2, U6, U12, U16).
#[tokio::test]
async fn a_build_tried_again_whose_link_was_pointed_away_is_held_by_neither_root() {
    let (mut tern, path, was) = tried_again("rrr-mycelium");
    std::os::unix::fs::symlink(&path, tern.links().join("mycelium.unproved"))
        .expect("it stands unproved, as one tried again does");
    let other = tern.build("sss-mycelium", true);
    let link = tern.links().join(pointed::LINK);
    let moved = async {
        std::fs::remove_file(&link).expect("its link goes");
        std::os::unix::fs::symlink(&other, &link).expect("it is pointed away");
        Err(NO_NODE.to_owned())
    };
    let taken = started::settle(&tern.given, &was, moved).await;
    let why = format!("its health failed: {NO_NODE}{POINTED_AWAY}");
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("pointed back", Some(why.as_str())),
        "it stands no more, and says whose link it is now"
    );
    assert_eq!(
        (
            tern.linked(),
            std::fs::read_link(tern.links().join("mycelium.unproved")).ok()
        ),
        (Some(other.clone()), Some(path)),
        "its link is left as the other hand pointed it, and what says the build stands \
         unproved is left too, since it passed no trial"
    );
    assert!(
        !beside(&tern, "mycelium.was") && !beside(&tern, "mycelium.started"),
        "its trial is over"
    );
    assert!(
        !beside(&tern, pointed::TAKEN) && !beside(&tern, pointed::BEFORE),
        "neither of nix's roots of a build its link names no more is left"
    );
    assert_eq!(
        tern.restarts.load(Ordering::SeqCst),
        1,
        "and it restarts, as what its link names"
    );
    // Started as what its link names now, it finds no trial to point
    // back from (round 000030: U5).
    tern.given.runs = other.join("bin/mycelium");
    assert!(
        matches!(started::started(&tern.given), Started::Standing),
        "the build its link names now stands, on no trial"
    );
    assert_eq!(tern.linked(), Some(other), "and its link names it still");
}

// A link taken away was said to have been pointed away, and the node
// to be started as what its link names, where no link names anything
// (round 000030: U3, U5, U11, U14). Here the root of the build
// before names an older build, as where nix couldn't hold the build
// its link named: one naming another build is another take's.
#[tokio::test]
async fn a_build_tried_again_whose_link_was_taken_away_says_it_has_none() {
    let (tern, _, was) = tried_again("ttt-mycelium");
    let older = tern.build("ooo-mycelium", true);
    let before = tern.links().join(pointed::BEFORE);
    std::fs::remove_file(&before).expect("its root goes");
    std::os::unix::fs::symlink(&older, &before).expect("an older build is held");
    let link = tern.links().join(pointed::LINK);
    let taken_away = async {
        std::fs::remove_file(&link).expect("its link goes");
        Err(NO_NODE.to_owned())
    };
    let taken = started::settle(&tern.given, &was, taken_away).await;
    let why = format!(
        "its health failed: {NO_NODE}; its link was taken away meanwhile, and is left gone"
    );
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("pointed back", Some(why.as_str())),
        "it stands no more, and says its link is gone"
    );
    assert_eq!(tern.linked(), None, "no link is made in its place");
    assert!(
        !beside(&tern, "mycelium.was") && !beside(&tern, "mycelium.started"),
        "its trial is over"
    );
    assert_eq!(
        (
            std::fs::read_link(tern.links().join(pointed::TAKEN)).ok(),
            std::fs::read_link(&before).ok()
        ),
        (None, Some(older)),
        "nix's root of a build no link names is let go, and one of another build stays"
    );
    assert_eq!(
        tern.restarts.load(Ordering::SeqCst),
        1,
        "and it restarts, as its unit's own build"
    );
}

// A link that can't be read was taken for one pointed away: the fact
// said so of a link that named the build still, its node restarted
// onto the same build, and its trial was let go where it could be
// (round 000030: U3, U14).
#[tokio::test]
async fn a_build_tried_again_whose_link_cant_be_read_is_left_as_taken() {
    use std::os::unix::fs::PermissionsExt;
    let (tern, path, was) = tried_again("uuu-mycelium");
    let links = tern.links().to_path_buf();
    let shut = async {
        std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o000))
            .expect("its folder is shut");
        Err(NO_NODE.to_owned())
    };
    let taken = started::settle(&tern.given, &was, shut).await;
    std::fs::set_permissions(&links, std::fs::Permissions::from_mode(0o700))
        .expect("its folder is opened");
    let why = format!("its health failed: {NO_NODE}{NONE_BEFORE}");
    assert_eq!(
        (taken.ended.as_str(), taken.why.as_deref()),
        ("unproved", Some(why.as_str())),
        "a link that can't be read isn't said to have been pointed away"
    );
    assert_eq!(tern.linked(), Some(path.clone()), "its link names it still");
    assert_eq!(
        [pointed::BEFORE, pointed::TAKEN].map(|root| std::fs::read_link(links.join(root)).ok()),
        [Some(path.clone()), Some(path)],
        "and both of nix's roots of it stay"
    );
    assert_eq!(tern.restarts.load(Ordering::SeqCst), 0, "and none restarts");
}

// What says a build stands unproved outlasts every take, so one left
// naming a build the link names no more, by a pass that couldn't
// remove it, must neither have the standing build tried again nor
// outlast the next pass (round 000019: L4, L12, L20).
#[tokio::test]
async fn what_says_another_build_stands_unproved_tries_nothing_and_goes_at_the_next_pass() {
    let (mut tern, before, path) = restarted_on("yyy-mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its first start proves it");
    };
    let taken = started::settle(&tern.given, &was, async { Ok(()) }).await;
    assert_eq!(taken.ended, "took", "its health passed");
    std::os::unix::fs::symlink(&before, tern.links().join("mycelium.unproved"))
        .expect("left behind");
    let said = here(&tern.given, &mycelium_at(&path)).await;
    assert_eq!(
        said.expect("it is answered")["ended"],
        "took",
        "what is said of another build is no word on the build that stands"
    );
    assert_eq!(
        tern.restarts.load(Ordering::SeqCst),
        0,
        "so its node isn't restarted to try it"
    );

    let next = tern.build("zzz-mycelium", true);
    let said = here(&tern.given, &mycelium_at(&next)).await;
    assert_eq!(said.expect("it is taken")["ended"], "restarting");
    tern.given.runs = next.join("bin/mycelium");
    let Started::Proving(was) = started::started(&tern.given) else {
        panic!("its start proves the next");
    };
    tern.given.taking.notify_one();
    let taken = started::settle(&tern.given, &was, async { Ok(()) }).await;
    assert_eq!(taken.ended, "took", "its health passed");
    assert!(
        !beside(&tern, "mycelium.unproved"),
        "a pass lets go of what was said of a build its link names no more"
    );
}
