//! The tests of a run a room beside asks of a machine that keeps
//! which one made it: taken on the word of its link's end alone, where
//! no person works too, as a strictly fenced agent's begun in the
//! scratch of the quest it names, counted apart from what is asked
//! here, and held to how much it says and how long it runs.

use super::makers::{BESIDE, Keeps, a_room};
use super::*;

/// The quest skiff shares with each room beside it.
const QUEST: &str = "QEST-20261206-TIDING";

/// Two more rooms beside skiff.
const OTHERS: [&str; 2] = ["osprey", "kestrel"];

/// What every run asked from another machine was refused with here
/// before a room beside's was taken, and any other still is.
const NOTHING: &str = "runs nothing asked from another machine but the one its link's end says \
                       made it, and what that end let of a room beside it";

/// A run that goes on until it is stopped.
const GOES_ON: &str = "exec sleep 600";

/// Skiff, a room no person works on that keeps tern as the machine
/// that made it, its asker a link's end, sharing [`QUEST`] with wren
/// and each of [`OTHERS`] and keeping a scratch for it under `dir`.
fn a_room_sharing(dir: &Path) -> Shared<Memory> {
    a_room_sharing_where(dir, false)
}

/// Skiff as [`a_room_sharing`] makes it, a person working on it where
/// `attended` says so.
fn a_room_sharing_where(dir: &Path, attended: bool) -> Shared<Memory> {
    let (mut link, _) = a_room(dir, Keeps::AsAWorker, attended);
    link.scratch = Some(dir.join("scratch"));
    let places = link.shares.clone().expect("it shares");
    shares_quest(&places, QUEST, &[BESIDE, OTHERS[0], OTHERS[1]]);
    link
}

/// A run of `script` on skiff as its link's end hands on one that
/// `room`, a room beside it, asked for [`QUEST`].
fn handed_on(room: &str, script: &str) -> Run {
    Run {
        folder: None,
        by: Some(By::Agent(crate::declared::Kind::Strict)),
        from: Some(room.to_owned()),
        quest: Some(QUEST.to_owned()),
        proven: true,
        ..run_of("skiff", script)
    }
}

/// What a run said on its output, and how it ended.
async fn heard(mut said: mpsc::Receiver<Ran>) -> (Vec<u8>, Ran) {
    let mut out = Vec::new();
    loop {
        let ran = tokio::time::timeout(PATIENCE, said.recv()).await;
        match ran.expect("the run ends in time") {
            Some(Ran::Out(piece)) => out.extend(run::bytes(&piece).expect("base64")),
            Some(Ran::Err(_)) => {}
            Some(ended) => return (out, ended),
            None => panic!("the run says how it ended"),
        }
    }
}

/// Why `link` runs nothing of `asked`.
async fn refused(link: &Shared<Memory>, asked: Run) -> String {
    match link.run(asked).await {
        Ok((machine, _)) => panic!("it ran on {machine}"),
        Err(why) => why,
    }
}

// KP0L6A, 6 December 2026 (ad533d30), on what a build its room's door
// turns away needs to reach the room beside: each room's end of a link
// let a sibling room's run and marked it `proven` (#1168, #1222), a
// seat could ask one (#1240), and no room ran any, since where no
// person works a node ran nothing asked from another machine but its
// maker. Such a node now takes the mark, of a link's end alone, and
// runs it strictly fenced in the scratch of the quest it names.
#[tokio::test]
async fn a_room_no_person_works_on_runs_what_its_links_end_says_a_room_beside_asked() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let link = a_room_sharing(dir.path());
    let says = "echo ${FENCED:-unfenced}; pwd -P; echo \"$TMPDIR\"";
    let (on, said) = (link.run(handed_on(BESIDE, says)).await).expect("it is taken");
    assert_eq!(on, "skiff", "it runs on the machine it was asked of");
    let scratch = dir.path().join("scratch").join(QUEST).join("tmp");
    let real = fs::canonicalize(&scratch).expect("its quest's scratch was made");
    let (out, ended) = heard(said).await;
    assert_eq!(
        String::from_utf8_lossy(&out),
        format!("strict\n{}\n{}\n", real.display(), scratch.display()),
        "strictly fenced, begun in the scratch of its quest, which it is told as its \
         temporary folder"
    );
    assert_eq!(ended, Ran::Exited(0), "and it says how it ended");
    // Whoever it says asks: its link's end says a strictly fenced
    // agent, and a node takes no laxer word of it.
    let fence = By::Agent(crate::declared::Kind::Fence);
    for by in [None, Some(fence), Some(By::Person)] {
        let laxer = Run {
            by,
            ..handed_on(BESIDE, SAYS_ITS_FENCE)
        };
        let (_, said) = link.run(laxer).await.expect("it is taken");
        let (out, _) = heard(said).await;
        assert_eq!(
            String::from_utf8_lossy(&out),
            "strict\n",
            "one saying {by:?} is strictly fenced too"
        );
    }
}

// The mark is believed as the maker's word is: only of an asker that
// speaks for a link, where sessions run as an account of their own, so
// no session or fenced process here opens this socket to say a link
// proved a room beside asked. One unmarked is refused as it ever was.
#[tokio::test]
async fn a_run_marked_a_room_besides_is_believed_only_of_a_links_end() {
    let marked = "it came marked as one a room beside asked";
    let dir = tempfile::tempdir().expect("a temporary folder");
    let mut link = a_room_sharing(dir.path());
    let unmarked = Run {
        proven: false,
        ..handed_on(BESIDE, SAYS_ITS_FENCE)
    };
    let why = refused(&link, unmarked).await;
    assert!(
        why.contains(NOTHING) && !why.contains(marked),
        "one no end marked runs nothing, as before: {why}"
    );
    link.starts_apart = false;
    let why = refused(&link, handed_on(BESIDE, SAYS_ITS_FENCE)).await;
    assert!(
        why.contains(NOTHING) && why.contains(marked),
        "where sessions run as its node's account the mark is no proof: {why}"
    );
    link.starts_apart = true;
    link.client = Some(50);
    link.client_started = Some(500);
    let why = refused(&link, handed_on(BESIDE, SAYS_ITS_FENCE)).await;
    assert!(
        why.contains(NOTHING) && why.contains(marked),
        "a fenced process saying a link proved its run runs nothing: {why}"
    );
}

// HBZALA's row for a sibling room's run (0de6c93b): where it runs is
// chosen here, from its quest's id alone. A link's end hands on none
// that names a folder, the person's ask, or more of a machine than this one,
// and the node holds one so marked to the same, since the mark is all
// that lets it run; one whose quest keeps no scratch here, or isn't
// shared with the room that asked, begins nowhere, never in the node's
// home.
#[tokio::test]
async fn a_room_besides_run_begins_only_where_this_machine_puts_it() {
    /// What a case changes of a run its link's end would hand on.
    type Changed = fn(&mut Run);
    let cases: [(&str, Changed, &str); 7] = [
        (
            "naming a folder",
            |run| run.folder = Some(std::env::temp_dir()),
            "names a folder to run in",
        ),
        ("naming no quest", |run| run.quest = None, "names no quest"),
        (
            "said asked by the person",
            |run| run.asked_by = Some(By::Person),
            "is said asked by the person",
        ),
        (
            "needing cores",
            |run| {
                let four = std::num::NonZeroU32::new(4).expect("four is no zero");
                run.work.needs.push(Need::Cores(four));
            },
            "needs more of a machine than that it is skiff",
        ),
        (
            "preferring a machine",
            |run| run.work.prefers.push(Need::Machine("skiff".to_owned())),
            "prefers or tolerates something of a machine",
        ),
        (
            "for a quest not shared with the room",
            |run| run.quest = Some("QEST-20261206-UNSHRD".to_owned()),
            "isn't shared with \"wren\"",
        ),
        (
            "for what is no quest's id",
            |run| run.quest = Some("../../home".to_owned()),
            "names no quest's scratch",
        ),
    ];
    let dir = tempfile::tempdir().expect("a temporary folder");
    let link = a_room_sharing(dir.path());
    for (what, change, missed) in cases {
        let mut asked = handed_on(BESIDE, SAYS_ITS_FENCE);
        change(&mut asked);
        let why = refused(&link, asked).await;
        assert!(
            why.contains("handed on as \"wren\"'s, a room beside") && why.contains(missed),
            "one {what} runs nothing, and says which: {why}"
        );
    }
    // And where this machine keeps no scratch at all.
    let other = tempfile::tempdir().expect("a temporary folder");
    let mut link = a_room_sharing(other.path());
    link.scratch = None;
    let why = refused(&link, handed_on(BESIDE, SAYS_ITS_FENCE)).await;
    assert!(
        why.contains("begins nowhere") && why.contains("keeps no scratch"),
        "with no scratch to begin it in it runs nothing: {why}"
    );
}

// The same row: a room beside's runs are counted apart from what this
// room's own seats ask, four at once for one room and eight for all of
// them, so no sibling fills a room its own seats work on, and a place
// is free again once a run's asker lets go of it.
#[tokio::test]
async fn a_room_besides_runs_are_counted_apart_and_capped() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let link = a_room_sharing(dir.path());
    let mut going = Vec::new();
    for _ in 0..4 {
        going.push(link.run(handed_on(BESIDE, GOES_ON)).await.expect("taken"));
    }
    let fifth = refused(&link, handed_on(BESIDE, GOES_ON)).await;
    assert!(
        fifth.contains("4 runs for it go here already"),
        "a fifth for one room at once is refused: {fifth}"
    );
    for _ in 0..4 {
        let another = link.run(handed_on(OTHERS[0], GOES_ON)).await;
        going.push(another.expect("another room's are counted apart from wren's"));
    }
    let ninth = refused(&link, handed_on(OTHERS[1], GOES_ON)).await;
    assert!(
        ninth.contains("8 runs for rooms beside go here already"),
        "a ninth for all of them at once is refused: {ninth}"
    );
    let (_, said) = (link.run(run_of("skiff", SAYS_ITS_FENCE)).await)
        .expect("what is asked here is no room beside's, so it counts against none");
    assert_eq!(heard(said).await.1, Ran::Exited(0), "and runs to its end");
    // Wren's first is let go, as its link dropping lets it go.
    drop(going.remove(0));
    let retaken = async {
        loop {
            if let Ok(taken) = link.run(handed_on(BESIDE, SAYS_ITS_FENCE)).await {
                break taken;
            }
            tokio::task::yield_now().await;
        }
    };
    let (_, said) = tokio::time::timeout(PATIENCE, retaken)
        .await
        .expect("its place is free once it is let go");
    assert_eq!(heard(said).await.1, Ran::Exited(0), "and the next runs");
}

// The same row: what comes back is bounded. A run that says more than
// sixteen mebibytes, on either of its outputs, is stopped and its
// asker told why, never sent more.
#[tokio::test]
async fn a_room_besides_run_is_stopped_once_it_says_too_much() {
    const MOST: usize = 16 * 1024 * 1024;
    let dir = tempfile::tempdir().expect("a temporary folder");
    let link = a_room_sharing(dir.path());
    for floods in [
        "head -c 17000000 /dev/zero",
        "head -c 17000000 /dev/zero >&2",
    ] {
        let (_, said) = link.run(handed_on(BESIDE, floods)).await.expect("taken");
        let (out, ended) = heard(said).await;
        assert!(
            out.len() <= MOST,
            "{floods}: no more than the most is handed on: {}",
            out.len()
        );
        assert!(
            matches!(&ended, Ran::Failed(why) if why.contains("said more than 16 MiB")),
            "{floods}: it is stopped, and says why: {ended:?}"
        );
    }
}

// And the run is bounded in time: one going two hours is stopped and
// its asker told why. The clock here is the test's, so the two hours
// pass the moment nothing else is left to do.
#[tokio::test(start_paused = true)]
async fn a_room_besides_run_is_stopped_once_it_runs_too_long() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let link = a_room_sharing(dir.path());
    let began = tokio::time::Instant::now();
    let (_, mut said) = link.run(handed_on(BESIDE, GOES_ON)).await.expect("taken");
    let ended = loop {
        match said.recv().await {
            Some(Ran::Out(_) | Ran::Err(_)) => {}
            Some(ended) => break ended,
            None => panic!("the run says how it ended"),
        }
    };
    assert!(
        matches!(&ended, Ran::Failed(why) if why.contains("ran longer than two hours")),
        "it is stopped, and says why: {ended:?}"
    );
    assert!(
        began.elapsed() >= Duration::from_secs(2 * 60 * 60),
        "and no sooner than its two hours: {:?}",
        began.elapsed()
    );
}

// The row holds wherever the mark lets a run go. A room a person works
// on ran a room beside's as any run a proven machine asks: where it
// named, counted with nothing and bounded by nothing. It holds one so
// marked to the same as a room no person works on does, and still
// believes the mark of none but a link's end.
#[tokio::test]
async fn a_room_a_person_works_on_holds_a_room_besides_run_to_the_same() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let mut link = a_room_sharing_where(dir.path(), true);
    let says = "echo ${FENCED:-unfenced}; pwd -P";
    let (_, said) = (link.run(handed_on(BESIDE, says)).await).expect("it is taken");
    let scratch = dir.path().join("scratch").join(QUEST).join("tmp");
    let real = fs::canonicalize(&scratch).expect("its quest's scratch was made");
    assert_eq!(
        String::from_utf8_lossy(&heard(said).await.0),
        format!("strict\n{}\n", real.display()),
        "strictly fenced, begun in the scratch of its quest"
    );
    let named = Run {
        folder: Some(std::env::temp_dir()),
        ..handed_on(BESIDE, SAYS_ITS_FENCE)
    };
    let why = refused(&link, named).await;
    assert!(
        why.contains("names a folder to run in"),
        "one naming a folder runs nothing: {why}"
    );
    let mut going = Vec::new();
    for _ in 0..4 {
        going.push(link.run(handed_on(BESIDE, GOES_ON)).await.expect("taken"));
    }
    let fifth = refused(&link, handed_on(BESIDE, GOES_ON)).await;
    assert!(
        fifth.contains("4 runs for it go here already"),
        "a fifth for one room at once is refused: {fifth}"
    );
    drop(going);
    // A session's process forked away from the pi that fenced it.
    link.client = Some(50);
    link.client_started = Some(500);
    let why = refused(&link, handed_on(BESIDE, SAYS_ITS_FENCE)).await;
    assert!(
        why.contains("only a link to another machine says a run was asked from there"),
        "an agent here saying a link proved its run runs nothing, as before: {why}"
    );
}
