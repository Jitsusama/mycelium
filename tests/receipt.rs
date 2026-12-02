//! `mycelium receipt` as its own process, against a node standing in that
//! says a watch's first state and then the thread as it grows: following,
//! it ends well on the first cell that says it heard an answer, and ends
//! failed where the node holds no such ask, rather than reading the latest
//! messages as its thread.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;

/// How long the node standing in waits to be asked.
const PATIENCE: Duration = Duration::from_secs(20);

/// The ask the receipt is read of.
const ASK: &str = "1796170000000-F0BKO3-1-2f95756a";

/// A node at `socket` answering one watch with `said`, a line each, then
/// holding it open until the client goes, telling the line it was asked.
fn node_saying(socket: &Path, said: Vec<String>) -> mpsc::Receiver<String> {
    let listener = UnixListener::bind(socket).expect("the node's socket");
    let (telling, told) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((client, _)) = listener.accept() else {
            return;
        };
        let mut reading = BufReader::new(&client);
        let mut ask = String::new();
        let _ = reading.read_line(&mut ask);
        let _ = telling.send(ask);
        for line in said {
            let _ = writeln!(&client, "{line}");
        }
        // Held open, so only the receipt itself can end it well; it
        // reads nothing more, so this returns once the client hangs up.
        let _ = reading.read_line(&mut String::new());
    });
    told
}

/// A message's JSON line, as a watch says one: `id` from `from`,
/// answering `re`, with the omni ask record's `fields`.
fn message(id: &str, from: &str, re: &str, fields: &serde_json::Value) -> String {
    let mut message = json!({
        "id": id,
        "at": "2026-12-01T19:42:00Z",
        "from": from,
        "groups": ["peer.f0bko3"],
        "text": "said",
        "re": re,
    });
    if let (Some(message), Some(fields)) = (message.as_object_mut(), fields.as_object()) {
        message.extend(fields.clone());
    }
    json!({"Message": {"message": message}}).to_string()
}

/// `mycelium receipt` with `args`, asking the node at `socket`, its home
/// `home`, its times told in UTC.
fn receipt(home: &Path, socket: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .arg("receipt")
        .args(args)
        .env("HOME", home)
        .env("TZ", "UTC0")
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .output()
        .expect("mycelium runs")
}

#[test]
fn a_followed_receipt_ends_well_once_heard_and_failed_on_an_ask_not_held() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let answer = "1-launcher-1-aaaa0003";
    let said = vec![
        r#"{"Ok":"Watching"}"#.to_owned(),
        r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
        r#"{"MessagesChanged":{"messages":[]}}"#.to_owned(),
        message(
            answer,
            "launcher",
            ASK,
            &json!({"answers": {"choice": "Keep It"}}),
        ),
        message(
            "1-F0BKO3-1-aaaa0004",
            "F0BKO3",
            answer,
            &json!({"heard": true}),
        ),
    ];
    let asked = node_saying(&socket, said);
    let ran = receipt(home.path(), &socket, &[ASK, "--follow"]);
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let ask = asked.recv_timeout(PATIENCE).expect("the node is asked");
    let ask: serde_json::Value = serde_json::from_str(&ask).expect("the ask is JSON");
    assert_eq!(
        ask["Watch"]["after"], ASK,
        "the node is asked for what came after the ask: {ask}"
    );
    assert_eq!(
        ran.status.code(),
        Some(0),
        "a followed receipt ends well once a cell heard the answer: {stderr}"
    );
    assert_eq!(
        stdout,
        "launcher answered \"Keep It\" at Tue 19:42 (aaaa0003).\n\
         F0BKO3 heard aaaa0003 at Tue 19:42.\n",
        "each step is said as it comes"
    );

    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![
        r#"{"Ok":"Watching"}"#.to_owned(),
        r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
        format!(r#"{{"NotHeld":{{"id":"{ASK}"}}}}"#),
        r#"{"MessagesChanged":{"messages":[]}}"#.to_owned(),
    ];
    let _asked = node_saying(&socket, said);
    let ran = receipt(home.path(), &socket, &[ASK, "--follow"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        ran.status.code(),
        Some(1),
        "an ask the node doesn't hold ends failed: {stderr}"
    );
    assert!(
        stderr.contains(&format!("the node holds no message {ASK}")),
        "and says why: {stderr}"
    );
    assert!(
        ran.stdout.is_empty(),
        "the latest messages aren't read as its thread"
    );
}
