//! What `mycelium send` prints, asked of a node of its own: a sentence
//! for a person by default, saying what went where, and the node's answer
//! as one JSON line under `--json`, as it was before, for a program. A
//! refusal is a sentence on stderr and a failed exit, or, under `--json`,
//! the node's answer as before.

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
    let id = named_after(&plainly, "Sent ");
    assert_eq!(
        plainly,
        format!("Sent {id} to {GROUP}.\n"),
        "a plain send names its message and its group, and nothing else"
    );

    let answer = node.send(&["--re", id, GROUP]);
    let answering = said(&answer.stdout);
    assert!(answer.status.success(), "{answer:?}");
    let answered = named_after(&answering, "Sent ");
    assert_eq!(
        answering,
        format!("Sent {answered} to {GROUP}, answering {id}.\n"),
        "an answer names what it answers"
    );

    let proposal = node.send(&["--re", id, "--proposes", GROUP]);
    let proposing = said(&proposal.stdout);
    assert!(proposal.status.success(), "{proposal:?}");
    let proposed = named_after(&proposing, "Proposed ");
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

    let sent = node.send(&["--json", GROUP]);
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
}

#[test]
fn a_refused_send_says_why_on_stderr_and_fails() {
    let node = Node::started();
    // The node answers a name with @ in it with an error, and a realm it
    // has no flow into with a flow's refusal: each kind of no it says.
    let refusals: [(&[&str], &str); 2] = [
        (&["--from", "slack@kestrel", GROUP], "only the node speaks as"),
        (&["--from", "HARBOR", "--to-realm=lent", GROUP], "has no flow into the lent realm"),
    ];
    let send = |first: &[&str], words: &[&str]| {
        mycelium(node.home(), &[first, words].concat())
            .output()
            .expect("mycelium runs")
    };
    for (words, why) in refusals {
        let refused = send(&["send", "--text", "yes"], words);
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

        let json = send(&["send", "--json", "--text", "yes"], words);
        let printed = said(&json.stdout);
        assert!(json.status.success(), "{words:?}: {json:?}");
        assert!(
            printed.lines().count() == 1 && printed.contains(why),
            "{words:?} under --json is the node's answer as one line, as before: {printed:?}"
        );
    }
}
