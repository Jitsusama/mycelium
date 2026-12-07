use super::*;

#[test]
fn a_lend_that_cant_be_read_leaves_the_hand_and_one_that_refuses_takes_it_back() {
    let every = Duration::from_secs(3600);
    let mut here = Noted::of(Arc::new(Lender::handed(false, false)), "skiff");
    let noted = || {
        crate::lines::said()
            .iter()
            .filter(|said| {
                **said
                    == "mycelium: skiff is handed nothing new, and what it holds stands \
                        until it lapses: a lend isn't JSON"
            })
            .count()
    };
    let mut said_last = Some(Said::now(true));
    let unread = || Unhanded::Unread("a lend isn't JSON".to_owned());
    assert!(
        unhanded(&mut here, unread(), &mut said_last, every).is_none(),
        "a lend that can't be read says nothing"
    );
    assert!(
        said_last.as_ref().is_some_and(|said| said.handed),
        "so what was handed stands"
    );
    assert_eq!(noted(), 1, "and why is said");
    assert!(
        unhanded(&mut here, unread(), &mut said_last, every).is_none(),
        "as at the next look"
    );
    assert_eq!(noted(), 1, "where the same why is said no more");
    let refused = Unhanded::Refused("spend-watch won't let room be spent".to_owned());
    let taken = unhanded(&mut here, refused, &mut said_last, every);
    assert!(
        taken.is_some_and(|hands| hands.is_taken_back()),
        "a lend that reads and refuses takes it back"
    );
    assert!(
        said_last.as_ref().is_some_and(|said| !said.handed),
        "and that is what was said last"
    );
    assert!(
        crate::lines::said()
            .iter()
            .any(|said| said
                == "mycelium: skiff is handed no lend: spend-watch won't let room be spent"),
        "said as a hand taken back, which it is"
    );
    // A lend that can't be read after a take-back, or before this
    // link said anything, was said as leaving what the machine
    // holds standing, of a machine that may hold nothing.
    let may_hold_none = |machine: &str| {
        let line = format!(
            "mycelium: {machine} is handed nothing, and nothing it may hold is taken \
             back: a lend isn't JSON"
        );
        crate::lines::said()
            .iter()
            .filter(|said| **said == line)
            .count()
    };
    assert!(unhanded(&mut here, unread(), &mut said_last, every).is_none());
    assert_eq!(
        (noted(), may_hold_none("skiff")),
        (1, 1),
        "a why that comes back after a take-back is said again, and of nothing held"
    );
    let mut wren = Noted::of(Arc::new(Lender::handed(false, false)), "wren");
    let mut nothing_said = None;
    assert!(unhanded(&mut wren, unread(), &mut nothing_said, every).is_none());
    assert_eq!(
        (nothing_said.is_none(), may_hold_none("wren")),
        (true, 1),
        "as is one found before this link said anything"
    );
}

// A fault that outlasts the hand, as a lend file broken a minute
// after a budget was handed and broken another way half an hour
// on: the log said what the machine holds stands, of a machine
// whose hand had lapsed, the link up all the while.
#[tokio::test(start_paused = true)]
async fn a_why_that_comes_once_the_hand_has_lapsed_isnt_said_as_one_standing() {
    use crate::lend::lender::HANDED_LASTS;

    let every = Duration::from_secs(3600);
    let mut here = Noted::of(Arc::new(Lender::handed(false, false)), "kestrel");
    let said = |words: &str| {
        crate::lines::said()
            .iter()
            .filter(|said| *said == words)
            .count()
    };
    let stands = |why: &str| {
        said(&format!(
            "mycelium: kestrel is handed nothing new, and what it holds stands until it \
             lapses: {why}"
        ))
    };
    let mut said_last = Some(Said::now(true));
    tokio::time::advance(HANDED_LASTS.saturating_sub(Duration::from_secs(1))).await;
    let unread = Unhanded::Unread("it isn't a lend at line 3, column 4".to_owned());
    assert!(unhanded(&mut here, unread, &mut said_last, every).is_none());
    assert_eq!(
        stands("it isn't a lend at line 3, column 4"),
        1,
        "a hand within its time with a link is said to stand"
    );
    tokio::time::advance(Duration::from_secs(1)).await;
    let unread = Unhanded::Unread("it isn't a lend at line 5, column 6".to_owned());
    assert!(unhanded(&mut here, unread, &mut said_last, every).is_none());
    assert_eq!(
        (
            stands("it isn't a lend at line 5, column 6"),
            said(
                "mycelium: kestrel is handed nothing, and nothing it may hold is taken \
                 back: it isn't a lend at line 5, column 6"
            )
        ),
        (0, 1),
        "one past it has lapsed, the link up since, so nothing is said to stand"
    );
    assert!(
        said_last.as_ref().is_some_and(|said| said.handed),
        "and what was said last is as it was: nothing is sent or taken back"
    );
}

// A link that comes up while the lend file is broken, or the key's
// command fails, has handed nothing: the reason is said through
// the same look a link's loop makes, and of nothing held.
#[tokio::test]
async fn a_link_that_comes_up_to_a_fault_says_nothing_it_may_hold_is_taken_back() {
    use super::super::tests::{handing_tern, rewritten};

    let every = Duration::from_secs(3600);
    let may_hold_none = || {
        crate::lines::said()
            .iter()
            .filter(|said| {
                said.starts_with(
                    "mycelium: tern is handed nothing, and nothing it may hold is taken \
                     back: ",
                )
            })
            .count()
    };
    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    rewritten(&dir.path().join("lends.json"), "{");
    let (mut noted, mut said_last) = (Noted::of(lender.clone(), "tern"), None);
    let unread = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(unread.is_none(), "a lend that can't be read sends nothing");
    assert_eq!(
        (may_hold_none(), said_last.is_none()),
        (1, true),
        "and before this link handed anything, it is said of nothing held"
    );
    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    rewritten(&dir.path().join("key.sh"), "exit 1\n");
    let (mut noted, mut said_last) = (Noted::of(lender.clone(), "tern"), None);
    let keyless = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(keyless.is_none(), "a key not had sends nothing");
    assert_eq!(
        (may_hold_none(), said_last.is_none()),
        (2, true),
        "as is a key not had before this link handed anything"
    );
}

// Past the most a lender notes it noted no other machine and forgot
// none: a machine handed no budget held its place for the node's
// whole run, linked or not, and each machine past them was said at
// every link-up. The one forgotten is the one asked of longest ago,
// whenever it was first noted: wren-1, asked of again, outlasts
// wren-2.
#[test]
fn past_the_most_a_lender_forgets_the_reason_it_noted_longest_ago() {
    use crate::lend::lender::NOTED_MOST;

    let lender = Arc::new(Lender::handed(false, false));
    for kept in 0..NOTED_MOST {
        assert!(lender.notes_anew(&format!("wren-{kept}"), "a lend isn't JSON"));
    }
    let (no_budget, most) = ("its lend here names no budget to hand it", NOTED_MOST);
    assert!(
        lender.notes_anew("wren-5", no_budget) && !lender.notes_anew("wren-0", "a lend isn't JSON"),
        "a machine among the most, noted again, takes no other's place"
    );
    assert!(
        lender.notes_anew("wren-0", no_budget),
        "a machine noted has each new reason noted, which is then the latest"
    );
    let said = || {
        crate::lines::said()
            .iter()
            .filter(|said| **said == "mycelium: skiff is handed no lend: a lend isn't JSON")
            .count()
    };
    assert!(
        !lender.notes_anew("wren-1", "a lend isn't JSON"),
        "a machine asked of again is said nothing new, and is the latest asked of"
    );
    let mut here = Noted::of(lender.clone(), "skiff");
    here.note("a lend isn't JSON");
    here.note("a lend isn't JSON");
    assert_eq!(said(), 1, "a machine past the most is said once");
    Noted::of(lender.clone(), "skiff").note("a lend isn't JSON");
    assert_eq!(
        said(),
        1,
        "and not again at its next link, the lender having noted it"
    );
    assert!(
        lender.notes_anew("wren-2", "a lend isn't JSON"),
        "in place of the machine asked of longest ago, which is said anew when next asked"
    );
    assert!(
        !lender.notes_anew("wren-1", "a lend isn't JSON")
            && !lender.notes_anew("wren-0", no_budget)
            && !lender.notes_anew(&format!("wren-{}", most - 1), "a lend isn't JSON"),
        "while those noted later are kept, one whose reason changed among them"
    );
    // Skiff's own turn to be forgotten comes: the handing that said
    // its reason keeps it from every look, and its next link says
    // it once more.
    for later in 0..most {
        assert!(lender.notes_anew(&format!("tern-{later}"), "a lend isn't JSON"));
    }
    here.note("a lend isn't JSON");
    assert_eq!(
        said(),
        1,
        "forgotten by the lender, it isn't said at a look"
    );
    Noted::of(lender, "skiff").note("a lend isn't JSON");
    assert_eq!(said(), 2, "and is said once more at its next link");
    here.none();
    here.note("a lend isn't JSON");
    assert_eq!(
        said(),
        3,
        "and a reason forgotten as a budget is handed is said again"
    );
}

// A look that found the budget standing within the pace sent
// nothing and left the reason last said noted, so a fault that
// came back after a mend was never said again.
#[tokio::test]
async fn a_reason_over_while_a_budget_stands_is_said_again_when_it_comes_back() {
    use super::super::tests::{handing_tern, rewritten};

    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    let file = dir.path().join("lends.json");
    let lend = std::fs::read_to_string(&file).expect("the lend as written");
    let every = Duration::from_secs(3600);
    let mut noted = Noted::of(lender.clone(), "tern");
    let mut said_last = None;
    let standing = || {
        crate::lines::said()
            .iter()
            .filter(|said| {
                said.starts_with(
                    "mycelium: tern is handed nothing new, and what it holds stands until \
                     it lapses: ",
                )
            })
            .count()
    };
    let handed = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(
        handed.is_some_and(|hands| !hands.is_taken_back()),
        "its budget is handed"
    );
    rewritten(&file, "{");
    let unread = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(unread.is_none(), "a lend that can't be read sends nothing");
    assert_eq!(standing(), 1, "and why is said");
    rewritten(&file, &lend);
    let mended = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(
        mended.is_none(),
        "its budget its own again within the pace, nothing is sent"
    );
    rewritten(&file, "{");
    let again = to_say(lender.looks_at("tern"), &mut noted, &mut said_last, every).await;
    assert!(again.is_none());
    assert_eq!(standing(), 2, "the fault that came back is said again");
}

// A look that found the budget standing within its pace forgot the
// reason the lender noted, though it had asked no key: so of two
// links to one machine, a key not had was said once by each.
#[tokio::test]
async fn a_key_not_had_is_said_once_though_another_link_finds_the_budget_standing() {
    use super::super::tests::{handing_tern, rewritten};

    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    let (due, within) = (Duration::ZERO, Duration::from_secs(3600));
    let (mut first, mut second) = (
        (Noted::of(lender.clone(), "tern"), None),
        (Noted::of(lender.clone(), "tern"), None),
    );
    let standing = || {
        crate::lines::said()
            .iter()
            .filter(|said| {
                said.starts_with(
                    "mycelium: tern is handed nothing new, and what it holds stands until \
                     it lapses: ",
                )
            })
            .count()
    };
    for (noted, said_last) in [&mut first, &mut second] {
        let handed = to_say(lender.looks_at("tern"), noted, said_last, within).await;
        assert!(
            handed.is_some_and(|hands| !hands.is_taken_back()),
            "each link hands its budget"
        );
    }
    rewritten(&dir.path().join("key.sh"), "exit 1\n");
    // The first link's pace is out, so it asks the key; the second
    // is within its own, so its look asks none.
    let keyless = to_say(lender.looks_at("tern"), &mut first.0, &mut first.1, due).await;
    assert!(keyless.is_none(), "a key not had sends nothing");
    assert_eq!(standing(), 1, "and why is said");
    let stands = to_say(
        lender.looks_at("tern"),
        &mut second.0,
        &mut second.1,
        within,
    )
    .await;
    assert!(stands.is_none(), "a budget standing sends nothing");
    let keyless = to_say(lender.looks_at("tern"), &mut second.0, &mut second.1, due).await;
    assert!(keyless.is_none());
    assert_eq!(
        standing(),
        1,
        "the look that asked no key forgot no reason, so the lender says it once"
    );
}

/// One link's handing: what it noted and what it said last.
type Link = (Noted, Option<Said>);

/// Two links to tern on `lender`, each having handed its budget.
async fn two_links_handed(lender: &Arc<Lender>) -> (Link, Link) {
    let mut links = (
        (Noted::of(lender.clone(), "tern"), None),
        (Noted::of(lender.clone(), "tern"), None),
    );
    for link in [&mut links.0, &mut links.1] {
        let handed = looks(lender, link, WITHIN).await;
        assert!(
            handed.is_some_and(|hands| !hands.is_taken_back()),
            "each link hands its budget"
        );
    }
    links
}

/// A pace no look of a test is past.
const WITHIN: Duration = Duration::from_secs(3600);

/// What `link`'s look at tern says, handing again `every` so often.
async fn looks(lender: &Lender, link: &mut Link, every: Duration) -> Option<Hands> {
    to_say(lender.looks_at("tern"), &mut link.0, &mut link.1, every).await
}

/// How many lines of the log start with `words`.
fn said_starting(words: &str) -> usize {
    crate::lines::said()
        .iter()
        .filter(|said| said.starts_with(words))
        .count()
}

// A look that found the budget standing forgot whatever the lender
// noted wherever its own handing held any reason: so a key not had
// that another link noted since was forgotten, and said again at the
// next link-up.
#[tokio::test]
async fn a_look_that_finds_the_budget_standing_leaves_a_key_not_had_another_link_noted() {
    use super::super::tests::{handing_tern, rewritten};

    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    let file = dir.path().join("lends.json");
    let lend = std::fs::read_to_string(&file).expect("the lend as written");
    let (mut first, mut second) = two_links_handed(&lender).await;
    // The second link notes a lend that can't be read. It is mended as
    // the key's command starts to fail, and the first, its pace out,
    // asks the key.
    rewritten(&file, "{");
    assert!(looks(&lender, &mut second, WITHIN).await.is_none());
    rewritten(&file, &lend);
    rewritten(&dir.path().join("key.sh"), "exit 1\n");
    assert!(looks(&lender, &mut first, Duration::ZERO).await.is_none());
    assert_eq!(
        said_starting("mycelium: tern is handed nothing new, and what it holds stands"),
        2,
        "the lend not read and the key not had are each said"
    );
    assert!(
        looks(&lender, &mut second, WITHIN).await.is_none(),
        "the second's look finds the budget standing and asks no key"
    );
    let mut third = (Noted::of(lender.clone(), "tern"), None);
    assert!(looks(&lender, &mut third, WITHIN).await.is_none());
    assert_eq!(
        said_starting("mycelium: tern is handed nothing, and nothing it may hold is taken back"),
        0,
        "the key not had is noted still, so a link that comes up says it no more"
    );
}

// A reason a link noted outlived the link wherever the other's look
// had noted none of its own: so the same fault, back after a mend,
// was never said again.
#[tokio::test]
async fn a_reason_a_look_sees_over_is_forgotten_though_a_link_now_gone_noted_it() {
    use super::super::tests::{handing_tern, rewritten};

    let dir = tempfile::tempdir().expect("a temporary folder");
    let lender = Arc::new(handing_tern(dir.path()));
    let file = dir.path().join("lends.json");
    let lend = std::fs::read_to_string(&file).expect("the lend as written");
    let standing =
        || said_starting("mycelium: tern is handed nothing new, and what it holds stands");
    let (mut first, mut second) = two_links_handed(&lender).await;
    rewritten(&file, "{");
    assert!(looks(&lender, &mut first, WITHIN).await.is_none());
    assert_eq!(standing(), 1, "the first link says the lend isn't read");
    drop(first);
    rewritten(&file, &lend);
    assert!(
        looks(&lender, &mut second, WITHIN).await.is_none(),
        "the second's look finds the budget standing, the lend read again"
    );
    rewritten(&file, "{");
    assert!(looks(&lender, &mut second, WITHIN).await.is_none());
    assert_eq!(standing(), 2, "the fault that came back is said again");
}

// A link asked the lender only as its reason changed, so one that
// stood for weeks with one reason was asked of once and, past the
// most, forgotten before a machine that linked once a day later.
#[test]
fn a_link_whose_reason_stands_keeps_its_machines_place_at_each_look() {
    use crate::lend::lender::NOTED_MOST;

    let lender = Arc::new(Lender::handed(false, false));
    let mut here = Noted::of(lender.clone(), "skiff");
    here.note("a lend isn't JSON");
    for kept in 1..NOTED_MOST {
        assert!(lender.notes_anew(&format!("wren-{kept}"), "a lend isn't JSON"));
    }
    here.note("a lend isn't JSON");
    assert!(
        lender.notes_anew("tern", "a lend isn't JSON"),
        "a machine past the most is noted in another's place"
    );
    assert!(
        !lender.notes_anew("skiff", "a lend isn't JSON"),
        "which isn't the machine a link looked at since"
    );
    assert!(
        lender.notes_anew("wren-1", "a lend isn't JSON"),
        "but the one asked of longest ago"
    );
}
