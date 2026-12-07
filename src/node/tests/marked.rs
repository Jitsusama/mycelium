//! The tests of a node saying it keeps a record of what it says
//! under its own name, by the mark `node.keeps-spoken` among the
//! claims: what it does with each line held as it first says so,
//! what it says and does where it can't, and how it tries again.
//! What the node takes by that record is in `vouched.rs`, whose
//! helpers these borrow.

use super::vouched::{
    another_id, asking, laid, node, refusals_said, said_alone, skiff, written_by_a_link,
};
use super::*;

/// What the log was told of a node that couldn't say it keeps
/// records, in order.
fn unmarked_said() -> Vec<String> {
    (crate::lines::said().into_iter())
        .filter(|line| line.contains("couldn't say it keeps a record"))
        .collect()
}

// A node that can't say it keeps records, where none said so before,
// runs on as one from before did, each line under its name read as
// its own, and says so once. It tries again at each read of its
// store whole, so a fault that passes doesn't last the run.
#[tokio::test]
async fn a_node_that_cant_say_it_keeps_records_says_what_follows_and_tries_again() {
    let store = Memory::default();
    store.refuse_spoken(Some(io::ErrorKind::PermissionDenied));
    let shared = node("skiff", store);

    shared.read_messages();
    shared.read_messages();

    let said = unmarked_said();
    assert_eq!(said.len(), 1, "the log is told once a run: {said:?}");
    assert!(
        said[0].contains("is read as the node's and sent on"),
        "saying what the store reads by meanwhile: {}",
        said[0]
    );
    let before = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        shared.takes(&before),
        "with no node keeping records, a finding under its name wasn't read as the node's"
    );

    shared.store.refuse_spoken(None);
    shared.read_messages();
    let after = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        !shared.takes(&after),
        "the node never said so at a later read, so a line laid since reads as its own"
    );
    let said = crate::lines::said();
    assert!(
        (said.iter()).any(|line| line.contains("now keeps a record")),
        "and the log is told it does now: {said:?}"
    );
}

// Where a node said so before and the records can't be had now, no
// line under the name is taken or said, and the log says that, never
// that every line reads as the node's.
#[tokio::test]
async fn a_node_that_cant_reach_its_records_says_no_line_is_taken_or_said() {
    let shared = skiff();
    let written = written_by_a_link(&shared, Intent::Finding);
    shared
        .store
        .refuse_spoken(Some(io::ErrorKind::PermissionDenied));

    shared.read_messages();

    let said = unmarked_said();
    assert_eq!(said.len(), 1, "the log is told once a run: {said:?}");
    assert!(
        said[0].contains("no line kept under that name is taken")
            && !said[0].contains("is read as the node's"),
        "saying what the store reads by meanwhile: {}",
        said[0]
    );
    assert!(
        !shared.takes(&written),
        "a finding whose record couldn't be read was taken"
    );
    assert!(
        (shared.say(&asking("mycelium@skiff", Intent::Finding, None))).is_err(),
        "and the node said a line under its name with no record"
    );
}

/// A question to the cell `SKIFF1` laid under the node's own name with
/// an id that says it was sent a minute before now, as a hand that
/// would pass its line off as one of an earlier run dates it.
fn laid_earlier(shared: &Shared<Memory>) -> Message {
    let (id, mut body) = mesh::written(&asking("mycelium@skiff", Intent::Question, None), 1);
    let (sent, rest) = id
        .split_once('-')
        .expect("an id opens with when it was sent");
    let sent: i64 = sent.parse().expect("in milliseconds");
    let id = format!("{}-{rest}", sent - 60_000);
    body["id"] = json!(id);
    shared.store.send_here(&id, body.clone());
    mesh::message(&body).expect("a message in shape")
}

#[tokio::test]
async fn the_lines_a_node_holds_as_it_starts_are_said_together() {
    let shared = skiff();
    let mut held: Vec<String> = (0..20)
        .map(|_| laid(&shared, "mycelium@skiff", Intent::Question, None).id)
        .collect();

    // The node reads its store whole as it starts, and refuses each.
    shared.read_messages();
    let refused = shared.refused_ids();
    assert!(
        held.iter().all(|id| refused.contains(id)),
        "a line held as the node started was taken"
    );
    held.sort_by_cached_key(|id| (store::folders::sent_at(id), id.clone()));
    assert_eq!(
        refusals_said(),
        [format!(
            "mycelium: lines kept as from mycelium@skiff, which only this node speaks as, that \
             it held when it started: 20, the first {}; it said none of them this run, so it \
             takes none",
            held[0]
        )],
        "they are said together, and spend none of the sixteen"
    );

    // One laid since is said by its own id, though its id says it was
    // sent before the node started: when a line came is what the node
    // saw, never what its id says.
    let dated = laid_earlier(&shared);
    assert!(!shared.takes(&dated), "a question laid since was taken");
    // And so is one a later read of the store whole finds.
    let found = laid(&shared, "mycelium@skiff", Intent::Question, None);
    shared.read_messages();
    assert!(shared.refused_ids().contains(&found.id), "it was taken");
    let said = refusals_said();
    assert_eq!(
        said[1..],
        [said_alone(&dated.id), said_alone(&found.id)],
        "each is said by itself, the first two of sixteen"
    );
}

// A store is read whole again only as a watch misses a change, which
// may be never, so a node that couldn't say it keeps records tries
// again by the clock: a fault that passes leaves no run of the node
// reading every line under its name as its own.
#[tokio::test(start_paused = true)]
async fn a_node_that_couldnt_say_it_keeps_records_tries_again_by_the_clock() {
    let store = Memory::default();
    store.refuse_spoken(Some(io::ErrorKind::PermissionDenied));
    let shared = node("skiff", store);
    shared.read_messages();

    // The fault outlasts the try made as the task starts and the two
    // after it, so the one that lays the mark is a try made by the
    // clock after tries that failed.
    let trying = tokio::spawn(shared.clone().keeps_spoken_yet());
    tokio::time::sleep(signals::MARKS_EVERY * 2 + Duration::from_secs(1)).await;
    assert!(
        !trying.is_finished(),
        "it gave up while the node still couldn't say it keeps records"
    );
    let meanwhile = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        shared.takes(&meanwhile),
        "the mark was laid though the store refused it"
    );
    let said = unmarked_said();
    assert_eq!(said.len(), 1, "each failed try was said again: {said:?}");

    shared.store.refuse_spoken(None);
    tokio::time::timeout(Duration::from_secs(3600), trying)
        .await
        .expect("it ends once the node has said so, within the hour")
        .expect("the task ends well");

    let after = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        !shared.takes(&after),
        "the node never said so by the clock, so a line laid since reads as its own"
    );
}

// The first node to say it keeps records opens every line its store
// holds, to find those under its name. One that couldn't lay the mark
// tries again, and gives the store the lines its first try found: no
// later try opens a line again, and each found then keeps reading as
// the node's once the mark is laid.
#[tokio::test]
async fn a_node_trying_again_to_say_it_keeps_records_opens_no_line_twice() {
    let store = Memory::default();
    store.refuse_spoken(Some(io::ErrorKind::PermissionDenied));
    let shared = node("skiff", store);
    let first = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    laid_earlier(&shared);
    shared.read_messages();
    let said = unmarked_said();
    assert_eq!(said.len(), 1, "the node tried, and couldn't: {said:?}");

    let read = shared.store.messages_read();
    shared.read_messages();
    assert_eq!(
        shared.store.messages_read() - read,
        0,
        "a later try opened the lines the store holds again"
    );

    shared.store.refuse_spoken(None);
    shared.read_messages();
    assert!(
        shared.takes(&first),
        "a line the first try found was given no record as the mark was laid"
    );
}

// A node as it is run tries by the clock: nothing else reads its store
// whole again once it has started, so without that try a fault at its
// start would leave every line under its name read as its own for the
// run.
#[tokio::test(start_paused = true)]
async fn a_running_node_that_couldnt_say_it_keeps_records_does_by_the_clock() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    // One line held, so the first try is seen to ask for what is held.
    let (id, body) = mesh::written(&asking("SKIFF2", Intent::Fyi, None), 1);
    store.send_here(&id, body);
    store.refuse_spoken(Some(io::ErrorKind::PermissionDenied));
    // A socket binds only in a folder of its owner's alone.
    let folder = dir.path().join("skiff");
    DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700)
        .create(&folder)
        .expect("the machine's folder, its owner's alone");
    let (_stop, _node) = alone(&store, "skiff", &folder.join("work.sock"));
    let tried = async {
        while store.messages_read() == 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), tried)
        .await
        .expect("the node reads its store whole as it starts");
    assert!(
        store.spoke("none", "0000").expect("the store can tell"),
        "the mark was laid though the store refused it"
    );

    store.refuse_spoken(None);
    let marked = async {
        while store.spoke("none", "0000").unwrap_or(true) {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    };
    tokio::time::timeout(signals::MARKS_EVERY * 3, marked)
        .await
        .expect("the node says it keeps records by the clock, with no read of its store whole");
}

// Before the mark stands a record that can't be kept stops no line and
// is dropped with nothing said. The node holds what it said itself
// since, and gives the store each as it lays the mark, so a fault that
// passes disowns none of its own lines.
#[tokio::test]
async fn a_line_the_node_said_while_it_couldnt_lay_the_mark_keeps_its_record() {
    let store = Memory::default();
    store.refuse_spoken(Some(io::ErrorKind::PermissionDenied));
    let shared = node("skiff", store.clone());
    shared.read_messages();
    let said = shared
        .say(&asking("mycelium@skiff", Intent::Finding, None))
        .expect("with no mark standing the node says it");
    // One another hand laid meanwhile is given none.
    let meanwhile = laid(&shared, "mycelium@skiff", Intent::Finding, None);

    shared.store.refuse_spoken(None);
    shared.read_messages();

    let whole = mesh::digest(&said).expect("a digest").to_hex();
    assert!(
        (store.spoke(&said.id, &whole)).expect("the store can tell"),
        "the line the node said while it couldn't lay the mark has no record now it is laid"
    );
    let again = node("skiff", store);
    again.read_messages();
    assert!(
        again.takes(&said),
        "so the node's next start refuses its own finding"
    );
    assert!(
        !again.takes(&meanwhile),
        "a finding another hand laid meanwhile was given a record"
    );
}

// A line that can't be read as the node first lists those under its
// name is given no record and never stops the mark: a file laid to
// that end would else keep every line read as the node's. How many
// were so is said.
#[tokio::test]
async fn a_held_line_that_cant_be_read_never_stops_the_mark_and_is_said() {
    let store = Memory::default();
    let unread = another_id("mycelium@skiff");
    store.send_here(&unread, json!({"id": unread, "from": "mycelium@skiff"}));
    let shared = node("skiff", store);

    shared.read_messages();

    let after = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        !shared.takes(&after),
        "a line that didn't read kept the mark unlaid, so one laid since reads as the node's"
    );
    let said: Vec<String> = (crate::lines::said().into_iter())
        .filter(|line| line.contains("of the lines held as this node first"))
        .collect();
    assert_eq!(said.len(), 1, "the log is told once: {said:?}");
    assert!(
        said[0].contains("couldn't read 1 of") && said[0].contains(&unread),
        "how many, and the first by its id: {}",
        said[0]
    );
}

// The fake keeps the folders' rule: a held line stamped ahead of the
// clock is given no record as the mark is first laid, since whoever
// lays a file chooses its id and that record would never be let go.
#[tokio::test]
async fn a_held_line_stamped_ahead_of_the_clock_is_given_no_record() {
    let store = Memory::default();
    let (id, mut body) = mesh::written(&asking("mycelium@skiff", Intent::Finding, None), 1);
    let (sent, rest) = id
        .split_once('-')
        .expect("an id opens with when it was sent");
    let sent: i64 = sent.parse().expect("in milliseconds");
    let ahead = format!("{}-{rest}", sent + 7 * 24 * 3_600_000);
    body["id"] = json!(ahead);
    store.send_here(&ahead, body.clone());
    let stamped = mesh::message(&body).expect("a message in shape");
    let shared = node("skiff", store);

    shared.read_messages();

    assert!(
        !shared.takes(&stamped),
        "a finding held under an id stamped a week ahead was given a record"
    );
}
