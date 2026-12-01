//! `mycelium watch` as its own process, against a node standing in that
//! sends the first state and then closes the watch, as a node going down
//! or letting go of a watch that fell behind does: it ends failed saying
//! so, since a reader can't otherwise tell a lost node from a watch that
//! ended. Asked to pick up after a message, it asks the node for it, and
//! says when the node holds no such message.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc;
use std::time::Duration;

/// How long the node standing in waits to be asked.
const PATIENCE: Duration = Duration::from_secs(20);

/// What the node standing in says before it closes the watch.
const FIRST_STATE: [&str; 3] = [
    r#"{"Ok":"Watching"}"#,
    r#"{"SessionsChanged":{"sessions":[]}}"#,
    r#"{"MessagesChanged":{"messages":[]}}"#,
];

/// A node at `socket` answering one watch with `said`, a line each, then
/// closing it, telling the line it was asked.
fn node_saying(socket: &Path, said: Vec<&'static str>) -> mpsc::Receiver<String> {
    let listener = UnixListener::bind(socket).expect("the node's socket");
    let (telling, told) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((client, _)) = listener.accept() else {
            return;
        };
        let mut ask = String::new();
        let _ = BufReader::new(&client).read_line(&mut ask);
        let _ = telling.send(ask);
        for line in said {
            let _ = writeln!(&client, "{line}");
        }
        // Dropping the connection closes the watch.
    });
    told
}

/// `mycelium watch` with `args`, asking the node at `socket`, its home
/// `home`.
fn watch(home: &Path, socket: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .arg("watch")
        .args(args)
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .output()
        .expect("mycelium runs")
}

#[test]
fn a_watch_the_node_closes_ends_failed_saying_so() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_saying(&socket, FIRST_STATE.to_vec());
    let ran = watch(home.path(), &socket, &["peer.*"]);
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        stdout.lines().count(),
        FIRST_STATE.len(),
        "each line the node said is printed: {stdout}"
    );
    assert_eq!(
        ran.status.code(),
        Some(1),
        "a closed watch ends failed: {stderr}"
    );
    assert!(
        stderr.contains("the node closed the watch"),
        "and says why: {stderr}"
    );
}

#[test]
fn a_watch_after_a_message_asks_for_it_and_says_when_it_isnt_held() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![
        FIRST_STATE[0],
        FIRST_STATE[1],
        r#"{"NotHeld":{"id":"m-7"}}"#,
        FIRST_STATE[2],
    ];
    let asked = node_saying(&socket, said);
    let ran = watch(
        home.path(),
        &socket,
        &["peer.*", "--recent", "3", "--after", "m-7"],
    );
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let ask = asked.recv_timeout(PATIENCE).expect("the node is asked");
    let ask: serde_json::Value = serde_json::from_str(&ask).expect("the ask is JSON");
    assert_eq!(
        ask["Watch"]["after"], "m-7",
        "the node is asked for what came after the message: {ask}"
    );
    assert!(
        stderr.contains("the node holds no message m-7, so the latest 3 come instead"),
        "a message the node doesn't hold is said to be: {stderr}"
    );
    assert!(
        String::from_utf8_lossy(&ran.stdout).contains(r#"{"NotHeld":{"id":"m-7"}}"#),
        "and printed as the node said it"
    );
}
