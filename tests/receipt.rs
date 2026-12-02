//! `mycelium receipt` as its own process, against a node standing in that
//! says a watch's first state and then the thread as it grows: following,
//! it ends well on the first cell that says it heard an answer, and ends
//! failed where the node holds no such ask, rather than reading the latest
//! messages as its thread, and reads the node's latest messages too where
//! it read the ask from its store when it started. Every run is bounded, so a receipt that never ends fails its case
//! rather than holding the suite.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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

/// A message as the node keeps it: `id` from `from` at 19:`at` on Tue
/// 1 Dec, answering `re`, with the omni ask record's `fields`.
fn kept(id: &str, from: &str, at: u8, re: &str, fields: &serde_json::Value) -> serde_json::Value {
    let mut message = json!({
        "id": id,
        "at": format!("2026-12-01T19:{at:02}:00Z"),
        "from": from,
        "groups": ["peer.f0bko3"],
        "text": "said",
        "re": re,
    });
    if let (Some(message), Some(fields)) = (message.as_object_mut(), fields.as_object()) {
        message.extend(fields.clone());
    }
    message
}

/// A message's JSON line, as a watch says one as it comes.
fn message(id: &str, from: &str, re: &str, fields: &serde_json::Value) -> String {
    let message = kept(id, from, 42, re, fields);
    json!({"Message": {"message": message}}).to_string()
}

/// The answer each case gives the ask, as the launcher keeps it.
fn answered(at: u8) -> serde_json::Value {
    kept(
        ANSWER,
        "launcher",
        at,
        ASK,
        &json!({"answers": {"choice": "Keep It"}}),
    )
}

/// The answer's id.
const ANSWER: &str = "1-launcher-1-aaaa0003";

/// A watch's first lines, its state holding `messages`, every one after
/// the ask.
fn opening(messages: &[serde_json::Value]) -> Vec<String> {
    vec![
        r#"{"Ok":"Watching"}"#.to_owned(),
        r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
        json!({"PickedUp": {"after": ASK}}).to_string(),
        json!({"MessagesChanged": {"messages": messages}}).to_string(),
    ]
}

/// `mycelium receipt` with `args`, asking the node at `socket`, its home
/// `home`, its times told in UTC.
fn receipt(home: &Path, socket: &Path, args: &[&str]) -> Output {
    let mut running = Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .arg("receipt")
        .args(args)
        .env("HOME", home)
        .env("TZ", "UTC0")
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mycelium runs");
    // What each case says fits a pipe's buffer, so it is read at the end.
    let deadline = Instant::now() + PATIENCE;
    while running.try_wait().expect("its state").is_none() {
        if Instant::now() > deadline {
            let _ = running.kill();
            let output = running.wait_with_output().expect("what it said");
            panic!("receipt {args:?} never ended: {output:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    running.wait_with_output().expect("what it said")
}

#[test]
fn a_heard_that_comes_ahead_of_its_answer_still_ends_a_followed_receipt() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let heard = kept(
        "1-F0BKO3-1-aaaa0004",
        "F0BKO3",
        43,
        ANSWER,
        &json!({"heard": true}),
    );
    let mut said = opening(&[]);
    said.push(json!({"Message": {"message": heard}}).to_string());
    said.push(json!({"Message": {"message": answered(42)}}).to_string());
    let _asked = node_saying(&socket, said);
    let ran = receipt(home.path(), &socket, &[ASK, "--follow"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        ran.status.code(),
        Some(0),
        "a heard that crossed a link first still counts: {stderr}"
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "launcher answered \"Keep It\" at Tue 19:42 (aaaa0003).\n\
         F0BKO3 heard aaaa0003 at Tue 19:43.\n",
        "its steps are said in the order they were sent, each once"
    );
}

#[test]
fn a_followed_receipt_ends_well_once_heard_and_failed_on_an_ask_not_held() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let mut said = opening(&[]);
    said.push(message(
        ANSWER,
        "launcher",
        ASK,
        &json!({"answers": {"choice": "Keep It"}}),
    ));
    said.push(message(
        "1-F0BKO3-1-aaaa0004",
        "F0BKO3",
        ANSWER,
        &json!({"heard": true}),
    ));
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
        stderr.contains(&format!(
            "the node can't pick up after {ASK}: it holds no such message"
        )),
        "and says why: {stderr}"
    );
    assert!(
        ran.stdout.is_empty(),
        "the latest messages aren't read as its thread"
    );
}

#[test]
fn an_ask_with_too_many_after_it_says_so_rather_than_that_it_is_not_held() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![
        r#"{"Ok":"Watching"}"#.to_owned(),
        r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
        json!({"NotHeld": {"id": ASK, "more_than": 1000}}).to_string(),
        r#"{"MessagesChanged":{"messages":[]}}"#.to_owned(),
    ];
    let _asked = node_saying(&socket, said);
    let ran = receipt(home.path(), &socket, &[ASK]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(1), "it ends failed: {stderr}");
    assert!(
        stderr.contains(&format!(
            "the node can't pick up after {ASK}: more than 1000 came after it"
        )),
        "and says the node holds it, but too far back: {stderr}"
    );
}

#[test]
fn a_node_too_old_to_pick_up_after_an_ask_is_refused_rather_than_read_as_quiet() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    // A node from before `after` gives the latest messages, telling neither
    // that it picked up after the ask nor that it doesn't hold it.
    let said = vec![
        r#"{"Ok":"Watching"}"#.to_owned(),
        r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
        r#"{"MessagesChanged":{"messages":[]}}"#.to_owned(),
    ];
    let _asked = node_saying(&socket, said);
    let ran = receipt(home.path(), &socket, &[ASK]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        (ran.status.code(), ran.stdout.is_empty()),
        (Some(1), true),
        "its silence isn't read as nothing answered: {stderr}"
    );
    assert!(
        stderr.contains("too old to pick up after an ask"),
        "and says why: {stderr}"
    );
}

/// A node at `socket` whose watch says `said`, and whose plain ask for
/// the latest messages is answered with `held`, whichever connection
/// comes first.
fn node_holding(socket: &Path, said: Vec<String>, held: Vec<serde_json::Value>) {
    let listener = UnixListener::bind(socket).expect("the node's socket");
    std::thread::spawn(move || {
        for client in listener.incoming().take(2) {
            let Ok(client) = client else {
                return;
            };
            let (saying, holding) = (said.clone(), held.clone());
            std::thread::spawn(move || {
                let mut reading = BufReader::new(&client);
                let mut ask = String::new();
                let _ = reading.read_line(&mut ask);
                if ask.contains("Watch") {
                    for line in saying {
                        let _ = writeln!(&client, "{line}");
                    }
                    let _ = reading.read_line(&mut String::new());
                } else {
                    let _ = writeln!(&client, "{}", json!({"Ok": {"Messages": holding}}));
                }
            });
        }
    });
}

#[test]
fn an_answer_the_node_heard_before_its_ask_still_reaches_the_receipt() {
    // Read from its store when the node started, the ask is followed by
    // what it heard since, and an answer from a clock running behind
    // sorts before it. Heard live, an answer that crossed a faster link
    // than its ask came before it. Either way the watch's first state
    // leaves it out, and only the node's latest messages hold it.
    for picked_up in [json!({"after": ASK, "stored": true}), json!({"after": ASK})] {
        let home = tempfile::tempdir().expect("a home");
        let socket = home.path().join("work.sock");
        let said = vec![
            r#"{"Ok":"Watching"}"#.to_owned(),
            r#"{"SessionsChanged":{"sessions":[]}}"#.to_owned(),
            json!({ "PickedUp": picked_up }).to_string(),
            json!({"MessagesChanged": {"messages": []}}).to_string(),
        ];
        node_holding(&socket, said, vec![answered(30)]);
        let ran = receipt(home.path(), &socket, &[ASK]);
        let stderr = String::from_utf8_lossy(&ran.stderr);
        assert_eq!(ran.status.code(), Some(0), "it reads: {stderr}");
        assert!(
            String::from_utf8_lossy(&ran.stdout)
                .starts_with("launcher answered \"Keep It\" at Tue 19:30 (aaaa0003).\n"),
            "the answer the watch left out is in it, picked up as {picked_up}: {}",
            String::from_utf8_lossy(&ran.stdout)
        );
    }
}
