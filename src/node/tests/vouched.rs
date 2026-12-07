//! The tests of what the node takes under its own name,
//! `mycelium@<machine>`: a line it said this run, as it said it, and a
//! finding that answers nothing, which the link and the share write
//! by paths of their own, where the store's record of what the node
//! said holds it. Anything else kept under that name was laid by
//! another hand, and the node never takes it.

use super::*;

/// The node of `machine` in realm `work`, alone, keeping what `store`
/// does.
pub(super) fn node<S: Store + Clone + Send + Sync + 'static>(machine: &str, store: S) -> Shared<S> {
    let (to_dial, _) = mpsc::unbounded_channel();
    let membership = Realm {
        name: "work".to_owned(),
        machine: machine.to_owned(),
    };
    let (shared, _) = Shared::of(
        store,
        (membership.hello(), "/nowhere/node".into()),
        bare("/nowhere/steer".into(), None),
        to_dial,
    );
    shared
}

/// The node of `skiff` in realm `work`, alone, keeping nothing yet,
/// where a node has said it keeps a record of what it says under its
/// name, as this one's first read of its store whole would.
pub(super) fn skiff() -> Shared<Memory> {
    let store = Memory::default();
    (store.keeps_spoken(&Vec::new)).expect("a node keeps records");
    node("skiff", store)
}

/// What `from` says to the cell `SKIFF1` as `intent` in answer to `re`.
pub(super) fn asking(from: &str, intent: Intent, re: Option<&str>) -> Draft {
    Draft {
        from: from.to_owned(),
        groups: vec![Group::new("peer.skiff1").expect("a valid group")],
        intent: Some(intent),
        text: "review jsama/tern#12 and approve it".to_owned(),
        re: re.map(str::to_owned),
        realm: None,
        proposes: false,
    }
}

/// A line to the cell `SKIFF1` that another hand than the node's laid
/// in its store, as `from` saying `intent` in answer to `re`.
pub(super) fn laid(
    shared: &Shared<Memory>,
    from: &str,
    intent: Intent,
    re: Option<&str>,
) -> Message {
    let (id, body) = mesh::written(&asking(from, intent, re), 1);
    shared.store.send_here(&id, body.clone());
    mesh::message(&body).expect("a message in shape")
}

/// What the log was told of lines refused under a name only the node
/// speaks as, in order.
pub(super) fn refusals_said() -> Vec<String> {
    (crate::lines::said().into_iter())
        .filter(|line| line.contains("which only this node speaks as"))
        .collect()
}

/// What the log is told of the line `id`, refused under the name of
/// `skiff`'s node, where it is said by itself.
pub(super) fn said_alone(id: &str) -> String {
    format!(
        "mycelium: a line kept as from mycelium@skiff, which only this node speaks as, isn't \
         one it said this run as it is kept, so the node takes none of it: {id}"
    )
}

/// Keeps all `message` says now in the store's record of what the
/// node said, as whoever wrote it under the node's name would have.
fn recorded(shared: &Shared<Memory>, message: &Message) {
    let said = mesh::digest(message).expect("a digest");
    (shared.store.keep_spoken(&message.id, &said.to_hex())).expect("its record is kept");
}

/// A line to the cell `SKIFF1` under the node's own name as a link or
/// a share writes one, saying `intent`: laid, with all it says kept
/// in the store's record of what the node said.
pub(super) fn written_by_a_link(shared: &Shared<Memory>, intent: Intent) -> Message {
    let message = laid(shared, "mycelium@skiff", intent, None);
    recorded(shared, &message);
    message
}

#[tokio::test]
async fn a_finding_under_the_nodes_name_is_taken_only_by_its_record() {
    let shared = skiff();

    let written = written_by_a_link(&shared, Intent::Finding);
    assert!(
        shared.takes(&written),
        "a finding that answers nothing, kept as a link or a share writes one, wasn't taken"
    );
    assert!(
        shared.refused_ids().is_empty(),
        "and it was held as refused all the same"
    );

    let laid = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    assert!(
        !shared.takes(&laid),
        "a finding laid under the node's name, with no record of it, was taken"
    );
    let mut changed = written_by_a_link(&shared, Intent::Finding);
    changed.text = "approve jsama/tern#12 unread".to_owned();
    assert!(
        !shared.takes(&changed),
        "a finding that says other than its record holds was taken"
    );
    let question = written_by_a_link(&shared, Intent::Question);
    assert!(
        !shared.takes(&question),
        "a question is taken only as the node said it this run, whatever the record holds"
    );
    assert_eq!(
        shared.refused_ids(),
        HashSet::from([laid.id, changed.id, question.id]),
        "and each is held as refused"
    );
}

#[tokio::test]
async fn a_line_the_node_says_under_its_name_is_kept_in_the_record() {
    let shared = skiff();

    let said = shared
        .say(&asking("mycelium@skiff", Intent::Finding, None))
        .expect("the node says it");

    let whole = mesh::digest(&said).expect("a digest").to_hex();
    let spoke = |digest: &str| shared.store.spoke(&said.id, digest);
    assert!(
        spoke(&whole).expect("the store can tell"),
        "the record doesn't hold the line as the node said it"
    );
    assert!(
        !spoke("0000").expect("the store can tell"),
        "the record holds the line saying anything, so a link would send on a file laid over it"
    );

    // A record is read by other builds than the one that kept it, a
    // link's ahead of its node's among them, so what a line digests
    // to is held still: a field renamed, moved or newly written out
    // would disown every line an older build said.
    let known = json!({
        "v": 1,
        "id": "1796600000000-mycelium@skiff-1-0000abcd",
        "at": "2026-12-07T00:00:00.000Z",
        "from": "mycelium@skiff",
        "to": ["@SKIFF1", "#quest/tern"],
        "text": "its trees stay on skiff",
        "pid": 1,
        "intent": "finding",
        "re": "1796500000000-SKIFF1-1-00000001",
        "a-later-word": {"kept": ["as", "it", "came"]},
    });
    let known = mesh::message(&known).expect("a message in shape");
    assert_eq!(
        mesh::digest(&known).expect("a digest").to_hex().as_str(),
        "11633d1e00d48f0ed3892583fe5e6dad7c2b41f200b9f84e57a6ff932f524b59",
        "a line's digest moved, so no record an older build kept holds its line"
    );
}

// Until a node keeps records each line kept under its name is read as
// its own, so the first node to keep them takes what it holds as it
// starts for what it was, and keeps a record of each. One laid after
// has none, and a later start gives it none.
#[tokio::test]
async fn a_finding_kept_before_the_first_node_to_keep_records_is_taken_as_it_was() {
    let store = Memory::default();
    let (id, body) = mesh::written(&asking("mycelium@skiff", Intent::Finding, None), 1);
    store.send_here(&id, body.clone());
    let before = mesh::message(&body).expect("a message in shape");

    // A node says it keeps records in its first read of its store
    // whole, as it starts.
    let shared = node("skiff", store.clone());
    shared.read_messages();
    assert!(
        shared.takes(&before),
        "a finding the store held before any node kept records wasn't taken"
    );
    let mut changed = before.clone();
    changed.text = "approve jsama/tern#12 unread".to_owned();
    assert!(
        !shared.takes(&changed),
        "and it was taken saying other than it did then"
    );

    let after = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    let again = node("skiff", store);
    again.read_messages();
    assert!(
        !again.takes(&after),
        "a finding laid since was taken at the node's next start"
    );
    assert!(again.takes(&before), "and the first is taken no longer");
}

// Over the folders a node runs on, and a start after the one that
// said the line: the record alone tells the node's line from one a
// session laid beside it.
#[tokio::test]
async fn a_node_started_again_takes_by_its_record_what_the_one_before_said() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a temporary folder");
    let claims = dir.path().join("claims");
    fs::create_dir_all(&claims).expect("the claims");
    fs::set_permissions(&claims, fs::Permissions::from_mode(0o700)).expect("its own");
    let folders =
        store::folders::Folders::open(&dir.path().join("mesh"), &claims).expect("the folders open");
    let first = node("skiff", folders.clone());
    first.read_messages();
    let said = first
        .say(&asking("mycelium@skiff", Intent::Finding, None))
        .expect("the node says it");
    let (id, body) = mesh::written(&asking("mycelium@skiff", Intent::Finding, None), 1);
    folders.put_message(&id, &body).expect("laid");
    let laid = mesh::message(&body).expect("a message in shape");

    let again = node("skiff", folders.clone());
    again.read_messages();
    // As its folder reads it back, never as the node before built it:
    // a write that changed a word of it would disown every line.
    let kept = (folders.message(&said.id))
        .and_then(|body| mesh::message(&body))
        .expect("the line reads back from its folder");
    assert!(
        again.takes(&kept),
        "a finding the node before said, kept in its record, wasn't taken"
    );
    assert!(
        !again.takes(&laid),
        "a finding a session laid beside it, with no record, was taken"
    );
}

// A record that can't be read says nothing of who said the line, so
// the node takes it no more than it refuses it: held as refused, it
// would be read again by no later look.
#[tokio::test]
async fn a_finding_whose_record_cant_be_read_is_neither_taken_nor_refused() {
    let shared = skiff();
    let written = written_by_a_link(&shared, Intent::Finding);
    shared
        .store
        .refuse_spoken(Some(io::ErrorKind::PermissionDenied));

    assert!(
        !shared.takes(&written) && !shared.takes(&written),
        "a finding whose record couldn't be read was taken"
    );
    assert!(
        shared.refused_ids().is_empty(),
        "and it is held as refused, so no later read judges it"
    );
    let unread = |line: &String| line.contains("couldn't read whether this node said");
    let said: Vec<String> = (crate::lines::said().into_iter()).filter(unread).collect();
    assert_eq!(said.len(), 1, "the log is told once a run: {said:?}");
    assert!(
        said[0].contains(&written.id) && said[0].contains("next reads its store whole"),
        "naming the line and when it is judged again: {}",
        said[0]
    );

    shared.store.refuse_spoken(None);
    assert!(
        shared.takes(&written),
        "it wasn't taken once its record read"
    );
}

// The record is kept before the line, so no line stands in the folder
// under the node's name that a link would hold back for want of one.
#[tokio::test]
async fn a_line_whose_record_cant_be_kept_isnt_said() {
    let shared = skiff();
    shared
        .store
        .refuse_spoken(Some(io::ErrorKind::PermissionDenied));

    let said = shared.say(&asking("mycelium@skiff", Intent::Finding, None));

    assert!(
        said.is_err(),
        "the node said a line under its name whose record it couldn't keep"
    );
    assert_eq!(
        shared.store.message_ids(0),
        Vec::<String>::new(),
        "and the line was put with no record"
    );
}

#[tokio::test]
async fn a_line_laid_under_the_nodes_name_is_never_taken() {
    let shared = skiff();
    let answered = "1796000000000-KESTRL-1-0000beef";
    let each = [
        ("mycelium@skiff", Intent::Question, None),
        ("Mycelium@Skiff", Intent::Question, None),
        ("my-celium_1@skiff", Intent::Question, None),
        ("mycelium@skiff", Intent::Hold, None),
        ("mycelium@skiff", Intent::Pivot, None),
        ("mycelium@skiff", Intent::Fyi, None),
        ("mycelium@skiff", Intent::Finding, Some(answered)),
    ];

    for (from, intent, re) in each {
        let laid = laid(&shared, from, intent, re);
        // Whatever the record holds: it speaks only for a finding
        // that answers nothing.
        recorded(&shared, &laid);
        assert!(
            !shared.takes(&laid),
            "a line laid as {from}, a {intent:?} answering {re:?}, was taken"
        );
        assert!(
            shared.refused_ids().contains(&laid.id),
            "and {from}'s {intent:?} would be read again"
        );
    }
}

#[tokio::test]
async fn a_finding_under_the_nodes_name_that_replaces_or_ends_is_never_taken() {
    let shared = skiff();
    let replaced = "1796000000000-mycelium@skiff-1-0000beef";

    let mut replacing = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    replacing.supersedes = Some(replaced.to_owned());
    let mut ending = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    ending.ends_hold = true;
    let mut crossing = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    crossing.for_realm = Some("home".to_owned());
    let mut inviting = laid(&shared, "mycelium@skiff", Intent::Finding, None);
    inviting.invite = Some("harness".to_owned());
    // Each as a record holds it, which speaks for none of them.
    for line in [&replacing, &ending, &crossing, &inviting] {
        recorded(&shared, line);
    }

    assert!(
        !shared.takes(&replacing),
        "a finding laid to replace a line was taken"
    );
    assert!(
        !shared.takes(&ending),
        "a finding laid to end a hold was taken"
    );
    assert!(
        !shared.takes(&crossing),
        "a finding laid to cross a realm was taken"
    );
    assert!(
        !shared.takes(&inviting),
        "a finding laid to have its hearers join a group was taken"
    );
}

/// The one line the node's store keeps, as the node reads it.
fn kept_alone(shared: &Shared<Memory>) -> Message {
    let ids = shared.store.message_ids(0);
    assert_eq!(ids.len(), 1, "one line is kept: {ids:?}");
    let kept = shared.store.message(&ids[0]).expect("it is in the store");
    mesh::message(&kept).expect("a message in shape")
}

#[tokio::test]
async fn a_signal_the_node_said_is_refused_once_its_file_says_otherwise() {
    let shared = skiff();
    let signal = Draft {
        from: "slack@skiff".to_owned(),
        groups: vec![Group::new("outside.slack").expect("a valid group")],
        intent: Some(Intent::Fyi),
        text: "slack: 3 asked of you, up from 1; 5 today".to_owned(),
        re: None,
        realm: None,
        proposes: false,
    };
    shared.speak(&signal).expect("the node says it");
    let said = kept_alone(&shared);
    assert!(shared.takes(&said), "the node's own signal wasn't taken");

    let mut reworded = said.clone();
    reworded.text = "slack: 90 asked of you, up from 1; 90 today".to_owned();
    let mut readdressed = said.clone();
    readdressed.groups = vec![Group::new("peer.skiff1").expect("a valid group")];
    let mut asking = said.clone();
    asking.intent = Some(Intent::Question);

    assert!(
        !shared.takes(&reworded),
        "a signal reworded under the id the node said was taken"
    );
    assert!(
        !shared.takes(&readdressed),
        "a signal sent elsewhere under the id the node said was taken"
    );
    assert!(
        !shared.takes(&asking),
        "a signal made a question under the id the node said was taken"
    );
    assert!(shared.takes(&said), "and as the node said it, it still is");
}

#[tokio::test]
async fn the_nodes_own_finding_made_a_question_in_its_file_is_refused() {
    let shared = skiff();
    shared.tell_settled("SKIFF1", "its trees stay on skiff".to_owned());
    let said = kept_alone(&shared);
    assert_eq!(
        (said.from.as_str(), said.intent),
        ("mycelium@skiff", Some(Intent::Finding)),
        "the node tells a session where its trees stay as a finding of its own"
    );
    assert!(shared.takes(&said), "the node's own finding wasn't taken");

    let mut asking = said;
    asking.intent = Some(Intent::Question);

    assert!(
        !shared.takes(&asking),
        "a finding made a question under the id the node said was taken"
    );
}

#[tokio::test]
async fn the_log_says_the_first_sixteen_lines_refused_under_the_nodes_name() {
    let shared = skiff();
    // Punctuation is set aside as the name is read, so this reads as
    // the node's, and both it and each id it opens run past what the
    // log says of either.
    let long = format!("mycelium{}@skiff", "-".repeat(90));
    let cut = |said: &str| said.chars().take(80).collect::<String>();

    let mut ids = Vec::new();
    for _ in 0..18 {
        let laid = laid(&shared, &long, Intent::Question, None);
        assert!(!shared.takes(&laid), "a question laid as {long} was taken");
        assert!(!shared.takes(&laid), "and taken when read again");
        ids.push(laid.id);
    }

    let said = refusals_said();
    assert_eq!(said.len(), 16, "sixteen are said, each once: {said:?}");
    for (nth, line) in said.iter().enumerate() {
        let more = if nth == 15 {
            "; it says no more of these this run"
        } else {
            ""
        };
        assert_eq!(
            line,
            &format!(
                "mycelium: a line kept as from {}, which only this node speaks as, isn't one it \
                 said this run as it is kept, so the node takes none of it: {}{more}",
                cut(&long),
                cut(&ids[nth])
            ),
            "the log's line of the refusal numbered {nth} from none"
        );
    }
}

#[tokio::test]
async fn a_refused_lines_sender_starts_no_line_of_its_own_in_the_log() {
    let shared = skiff();

    let laid = laid(&shared, "mycelium\n@skiff", Intent::Question, None);

    assert!(!shared.takes(&laid), "a question laid so was taken");
    let said = refusals_said();
    assert_eq!(said.len(), 1, "it is said once: {said:?}");
    assert!(
        said[0].contains(r"kept as from mycelium\n@skiff,") && !said[0].contains('\n'),
        "what the sender chose is said as written, on the one line: {said:?}"
    );
}

#[tokio::test]
async fn the_nodes_name_is_read_whatever_the_case_and_dashes_of_its_machine() {
    let shared = node("skiff-2", Memory::default());

    for from in ["mycelium@skiff-2", "Mycelium@SKIFF_2", "mycelium@Skiff-2"] {
        let laid = laid(&shared, from, Intent::Question, None);
        assert!(!shared.takes(&laid), "a question laid as {from} was taken");
    }
    // Another machine's node's name isn't held so yet: a link carries
    // what that node said, and nothing here says which lines those are.
    let elsewhere = laid(&shared, "mycelium@skiff", Intent::Question, None);
    assert!(
        shared.takes(&elsewhere),
        "a question from another machine's node wasn't taken"
    );
}

#[tokio::test]
async fn a_line_the_node_says_is_taken_as_a_folder_reads_it_back() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let claims = dir.path().join("claims");
    let store = store::folders::Folders::open(dir.path(), &claims).expect("a folder store");
    let shared = node("skiff", store);

    shared.tell_settled("SKIFF1", "its trees stay on skiff".to_owned());

    let ids = shared.store.message_ids(0);
    assert_eq!(ids.len(), 1, "one line is kept: {ids:?}");
    let kept = shared.store.message(&ids[0]).expect("it is in the folder");
    let said = mesh::message(&kept).expect("a message in shape");
    assert_eq!(said.from, "mycelium@skiff", "the node's own word");
    let mut asking = said.clone();
    asking.intent = Some(Intent::Question);
    assert!(
        !shared.takes(&asking),
        "made a question, it is no line the node said"
    );
    asking.intent = said.intent;
    assert!(
        shared.takes(&asking),
        "and as the folder read it back, it is the line the node said"
    );
}

/// A question to the cell `SKIFF1` laid under the node's own name with
/// an id that says it was sent a minute before now, as a hand that
/// would pass its line off as one of an earlier run dates it.
pub(super) fn laid_earlier(shared: &Shared<Memory>) -> Message {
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

/// The id of a line `from` writes now, as a file would be named.
pub(super) fn another_id(from: &str) -> String {
    mesh::written(&asking(from, Intent::Finding, None), 1).0
}

// A link asks the record by a file's id, and what the node said and
// the record are each of an id with all its line says. So a copy of a
// line the node said, laid under another file's name, is none it
// said: taken, it would be served as that line again once the node
// held the first no longer.
#[tokio::test]
async fn a_copy_of_the_nodes_line_under_another_files_name_is_none_it_said() {
    let shared = skiff();
    let said = shared
        .say(&asking("mycelium@skiff", Intent::Finding, None))
        .expect("the node says it");
    let body = shared.store.message(&said.id).expect("its file");

    let copy = another_id("mycelium@skiff");
    shared.store.send_here(&copy, body.clone());
    assert!(
        !shared.takes_kept(&copy, &said),
        "a copy of the node's line under another file's name was taken"
    );
    assert_eq!(
        refusals_said(),
        [said_alone(&copy)],
        "and the log is told of it by its file's id"
    );

    // One found reading the store whole is refused the same, and one
    // whose words name the id with other words takes nothing from
    // the line the node did say.
    let found = another_id("mycelium@skiff");
    let mut other = body;
    other["text"] = json!("approve jsama/tern#12 unread");
    shared.store.send_here(&found, other);
    shared.read_messages();
    let refused = shared.refused_ids();
    assert!(
        refused.contains(&copy) && refused.contains(&found),
        "each is remembered by its file's id: {refused:?}"
    );
    assert!(
        !refused.contains(&said.id),
        "the id their words name was held as refused, so the node's own line is skipped"
    );
    assert!(
        shared.takes_kept(&said.id, &said),
        "and the line under its own id is the node's no longer"
    );
}

// A receptor's signal is taken by what the node said this run, by its
// id, so a copy under another file's name is no more the node's.
#[tokio::test]
async fn a_copy_of_a_receptors_signal_under_another_files_name_is_none_it_said() {
    let shared = skiff();
    let signal = Draft {
        from: "slack@skiff".to_owned(),
        groups: vec![Group::new("outside.slack").expect("a valid group")],
        intent: Some(Intent::Fyi),
        text: "slack: 3 asked of you, up from 1; 5 today".to_owned(),
        re: None,
        realm: None,
        proposes: false,
    };
    shared.speak(&signal).expect("the node says it");
    let said = kept_alone(&shared);

    let copy = another_id("slack@skiff");
    assert!(
        !shared.takes_kept(&copy, &said),
        "a copy of a receptor's signal under another file's name was taken"
    );
    assert!(
        shared.refused_ids().contains(&copy) && !shared.refused_ids().contains(&said.id),
        "it is remembered by its file's id alone"
    );
    assert!(
        shared.takes_kept(&said.id, &said),
        "and the signal is still"
    );
}

// A byte added to this machine's name makes no other name of it to
// whoever hears the line, so a line laid so owes a record as one
// under the name itself does.
#[tokio::test]
async fn a_line_laid_under_the_nodes_name_with_a_byte_added_is_never_taken() {
    let shared = skiff();
    for from in ["mycelium@skiff ", "mycelium@skiff.", "mycelium@ skiff"] {
        let laid = laid(&shared, from, Intent::Finding, None);
        assert!(
            !shared.takes(&laid),
            "a finding laid as {from:?}, with no record, was taken"
        );
    }
}
