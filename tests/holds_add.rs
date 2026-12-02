//! `mycelium holds add` as its own process, against a node standing in
//! that refuses the session its program resumes: it asks the node first
//! and starts nothing, so a terminal moving a session into a hold never
//! starts a second pi beside one still live.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc;
use std::time::Duration;

/// How long the node standing in waits to be asked.
const PATIENCE: Duration = Duration::from_secs(20);

/// Why the node standing in refuses the hold.
const REFUSED: &str = "s-1 is still live on skiff, so it isn't reopened";

/// A node at `socket` answering one ask with `said`, telling the line it
/// was asked.
fn node_saying(socket: &Path, said: String) -> mpsc::Receiver<String> {
    let listener = UnixListener::bind(socket).expect("the node's socket");
    let (telling, told) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((client, _)) = listener.accept() else {
            return;
        };
        let mut ask = String::new();
        let _ = BufReader::new(&client).read_line(&mut ask);
        let _ = telling.send(ask);
        let _ = writeln!(&client, "{said}");
    });
    told
}

/// `mycelium holds add` with `args`, asking the node at `socket`, its
/// home `home`.
fn holds_add(home: &Path, socket: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .args(["holds", "add", "--detached", "--folder"])
        .arg(home)
        .arg("--")
        .args(args)
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .output()
        .expect("mycelium runs")
}

#[test]
fn a_hold_of_a_session_the_node_refuses_starts_nothing_and_says_why() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let asked = node_saying(&socket, serde_json::json!({ "Err": REFUSED }).to_string());
    // `true` stands in for pi, so a hold started by mistake runs nothing.
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        ran.status.code(),
        Some(1),
        "a refused hold ends failed: {stderr}"
    );
    assert!(stderr.contains(REFUSED), "and says why: {stderr}");
    assert!(
        ran.stdout.is_empty(),
        "no hold's id is printed, since none started: {}",
        String::from_utf8_lossy(&ran.stdout)
    );
    let ask = asked.recv_timeout(PATIENCE).expect("the node is asked");
    let ask: serde_json::Value = serde_json::from_str(&ask).expect("a line of JSON");
    assert_eq!(
        ask,
        serde_json::json!({"MayHold": {"command": ["true", "--session", "s-1"]}}),
        "the node is asked of the program as given"
    );
}
