//! What `mycelium send` prints, asked of a node of its own: a sentence
//! for a person by default, saying what went where, and the node's answer
//! as one JSON line under `-o json`, as it was before, for a program. A
//! refusal is a sentence on stderr and a failed exit, and under `-o json`
//! the node's answer as before on stdout too.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::{Child, Output};
use std::time::Duration;

use process::{made, mycelium};

mod process;

/// How long the node has to start.
const PATIENCE: Duration = Duration::from_secs(30);

/// The group every message here goes to.
const GROUP: &str = "peer.kelp01";

/// A node of the test's own, ended when the test is.
struct Node {
    home: tempfile::TempDir,
    process: Child,
}

impl Node {
    fn started() -> Self {
        let home = tempfile::tempdir().expect("a home");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(home.path().join("r"))
            .expect("its runtime folder is made");
        let process = mycelium(home.path(), &["node"])
            .stderr(fs::File::create(home.path().join("said")).expect("somewhere to say"))
            .spawn()
            .expect("the node starts");
        let socket = home.path().join("r").join("mycelium").join("work.sock");
        made(&home.path().join("r"), &socket, PATIENCE);
        Self { home, process }
    }

    fn home(&self) -> &Path {
        self.home.path()
    }

    /// `mycelium send` with `words` after it, from HARBOR.
    fn send(&self, words: &[&str]) -> Output {
        let send = ["send", "--from", "HARBOR", "--text", "yes"];
        mycelium(self.home(), &[send.as_slice(), words].concat())
            .output()
            .expect("mycelium runs")
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn said(output: &[u8]) -> String {
    String::from_utf8(output.to_vec()).expect("text")
}

/// The id of the newest message the node holds in [`GROUP`], read from
/// the node rather than from what a send printed. The node learns of a
/// sent message through its store's watch, a moment after the send has
/// answered, so this waits for a newest message other than `before`.
fn newest_id(node: &Node, before: Option<&str>) -> String {
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let listed = mycelium(node.home(), &["messages", GROUP, "--limit", "1"])
            .output()
            .expect("mycelium runs");
        let answer: serde_json::Value =
            serde_json::from_slice(&listed.stdout).expect("the node's answer as JSON");
        let newest = answer["Ok"]["Messages"][0]["id"].as_str();
        if let Some(id) = newest.filter(|id| Some(*id) != before) {
            return id.to_owned();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no new message in {GROUP}: {answer}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The one message id a sentence names after `opening`, as `Sent ID ...`.
fn named_after<'a>(sentence: &'a str, opening: &str) -> &'a str {
    sentence
        .strip_prefix(opening)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_else(|| panic!("{sentence:?} doesn't open with {opening:?}"))
}

#[test]
fn a_send_says_in_a_sentence_what_went_where() {
    let node = Node::started();

    let plain = node.send(&[GROUP]);
    let plainly = said(&plain.stdout);
    assert!(plain.status.success(), "{plain:?}");
    let id = newest_id(&node, None);
    let id = id.as_str();
    assert_eq!(
        plainly,
        format!("Sent {id} to {GROUP}.\n"),
        "a plain send names the message the node kept, and its group, and nothing else"
    );

    let answer = node.send(&["--re", id, GROUP]);
    let answering = said(&answer.stdout);
    assert!(answer.status.success(), "{answer:?}");
    let answered = newest_id(&node, Some(id));
    assert_ne!(answered, id, "the answer is a message of its own");
    assert_eq!(
        answering,
        format!("Sent {answered} to {GROUP}, answering {id}.\n"),
        "an answer names itself, then what it answers"
    );

    let proposal = node.send(&["--re", id, "--proposes", GROUP]);
    let proposing = said(&proposal.stdout);
    assert!(proposal.status.success(), "{proposal:?}");
    let proposed = newest_id(&node, Some(&answered));
    assert_eq!(
        named_after(&proposing, "Proposed "),
        proposed,
        "{proposing}"
    );
    assert_eq!(
        proposing,
        format!(
            "Proposed {proposed} to {GROUP} as an answer to {id}; the ask stays open until \
             the person confirms it.\n"
        ),
        "a proposal says it closed nothing"
    );
}

#[test]
fn a_send_asked_for_json_prints_the_nodes_answer_as_before() {
    let node = Node::started();

    let sent = node.send(&["-o", "json", GROUP]);
    assert!(sent.status.success(), "{sent:?}");
    let printed = said(&sent.stdout);
    assert_eq!(printed.lines().count(), 1, "one line: {printed:?}");
    let answer: serde_json::Value = serde_json::from_str(&printed).expect("a JSON line");
    assert_eq!(
        answer["Ok"]["Sent"]["groups"],
        serde_json::json!([GROUP]),
        "the node's answer, whole: {printed}"
    );
    assert_eq!(answer["Ok"]["Sent"]["text"], "yes", "{printed}");
    assert_eq!(
        answer["Ok"]["Sent"]["id"].as_str(),
        Some(newest_id(&node, None).as_str()),
        "{printed}"
    );
}

/// Each kind of no the node says, with words that bring it on: a name
/// with @ in it is answered with an error, and a realm it has no flow
/// into with a flow's refusal.
const REFUSALS: [(&[&str], &str, &str); 2] = [
    (
        &["--from", "slack@kestrel", GROUP],
        "Err",
        "only the node speaks as",
    ),
    (
        &["--from", "HARBOR", "--to-realm=lent", GROUP],
        "Refused",
        "has no flow into the lent realm",
    ),
];

#[test]
fn a_refused_send_says_why_on_stderr_and_fails() {
    let node = Node::started();
    for (words, _, why) in REFUSALS {
        let refused = refused(&node, &["send", "--text", "yes"], words);
        let told = said(&refused.stderr);
        assert_eq!(refused.status.code(), Some(1), "{words:?}: {refused:?}");
        assert!(
            told.starts_with("mycelium: ") && told.contains(why) && told.lines().count() == 1,
            "{words:?} is said as one line of why: {told:?}"
        );
        assert!(
            refused.stdout.is_empty(),
            "{words:?} prints nothing a reader of stdout would take as sent: {refused:?}"
        );
    }
}

// A program that left before reading the JSON line still sees the send
// fail, and why, since a reader gone is no answer that it went.
#[test]
fn a_refused_send_asked_for_json_fails_though_its_reader_left() {
    let node = Node::started();
    for (words, _, why) in REFUSALS {
        let (reader, writer) = std::io::pipe().expect("a pipe");
        drop(reader);
        let refused = mycelium(
            node.home(),
            &[["send", "-o", "json", "--text", "yes"].as_slice(), words].concat(),
        )
        .stdout(writer)
        .output()
        .expect("mycelium runs");
        assert_eq!(refused.status.code(), Some(1), "{words:?}: {refused:?}");
        let told = said(&refused.stderr);
        assert!(
            told.starts_with("mycelium: ") && told.contains(why) && told.lines().count() == 1,
            "{words:?} is said as one line of why: {told:?}"
        );
    }
}

/// `mycelium send` with `first` and then `words`, against `node`.
fn refused(node: &Node, first: &[&str], words: &[&str]) -> Output {
    mycelium(node.home(), &[first, words].concat())
        .output()
        .expect("mycelium runs")
}

// A program reading the JSON line still reads the node's answer as it
// always was, and its exit says the send failed, as a person's does.
#[test]
fn a_refused_send_asked_for_json_prints_the_nodes_answer_and_fails() {
    let node = Node::started();
    for (words, kind, why) in REFUSALS {
        let json = refused(&node, &["send", "-o", "json", "--text", "yes"], words);
        assert_eq!(json.status.code(), Some(1), "{words:?}: {json:?}");
        let printed = said(&json.stdout);
        assert_eq!(
            printed.lines().count(),
            1,
            "{words:?}: one line: {printed:?}"
        );
        let answer: serde_json::Value = serde_json::from_str(&printed).expect("a JSON line");
        let told = match kind {
            "Err" => answer["Err"].as_str(),
            _ => answer["Refused"]["why"].as_str(),
        };
        assert!(
            told.is_some_and(|told| told.contains(why)),
            "{words:?} is the node's {kind} answer, as before: {printed}"
        );
        let stderr = said(&json.stderr);
        assert!(
            stderr.starts_with("mycelium: ") && stderr.contains(why) && stderr.lines().count() == 1,
            "{words:?} says why on stderr too: {stderr:?}"
        );
    }
}
