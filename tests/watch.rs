//! `mycelium watch` as its own process, against a node standing in that
//! sends the first state and then closes the watch, as a node going down
//! or letting go of a watch that fell behind does: it ends failed saying
//! so, since a reader can't otherwise tell a lost node from a watch that
//! ended. Asked to pick up after a message, it asks the node for it, and
//! says when the node holds no such message, or is too old to pick up.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long the node standing in waits to be asked, and the watch to end
/// once the node has closed it.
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
/// `home`, killed and failing the test where it hasn't ended within
/// [`PATIENCE`], so a watch that never ends fails rather than hangs.
fn watch(home: &Path, socket: &Path, args: &[&str]) -> Output {
    let mut running = Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .arg("watch")
        .args(args)
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mycelium runs");
    let until = Instant::now() + PATIENCE;
    while running.try_wait().expect("its state reads").is_none() {
        if Instant::now() > until {
            let _ = running.kill();
            panic!("mycelium watch didn't end once the node closed the watch");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    running.wait_with_output().expect("what it said reads")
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

// Round 3 of #699: a watch let go, as a burst the node sends at once can
// let one go, ended without naming where its reader stopped, which is
// what it passes to --after to pick up.
#[test]
fn a_watch_the_node_closes_names_the_last_message_it_printed() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![
        FIRST_STATE[0],
        FIRST_STATE[1],
        // Each a line of its own, as the node says them.
        concat!(
            r#"{"MessagesChanged":{"messages":[{"id":"m-7","at":"2026-12-02T07:00:00.000Z","#,
            r#""from":"4UHC5Q","groups":["peer.x"],"text":"one"}]}}"#,
        ),
        concat!(
            r#"{"Message":{"message":{"id":"m-8","at":"2026-12-02T07:00:01.000Z","#,
            r#""from":"4UHC5Q","groups":["peer.x"],"text":"two"}}}"#,
        ),
    ];
    let _asked = node_saying(&socket, said);
    let ran = watch(home.path(), &socket, &["peer.*"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("the node closed the watch; pick up with --after m-8"),
        "it names the last message printed: {stderr}"
    );
}

// Round 4 of #699: nothing showed that a watch let go after its
// catch-up, which comes as one state, names that state's newest.
#[test]
fn a_watch_closed_after_its_catch_up_names_its_newest() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![
        FIRST_STATE[0],
        FIRST_STATE[1],
        concat!(
            r#"{"MessagesChanged":{"messages":[{"id":"m-7","at":"2026-12-02T07:00:00.000Z","#,
            r#""from":"4UHC5Q","groups":["peer.x"],"text":"one"},"#,
            r#"{"id":"m-8","at":"2026-12-02T07:00:01.000Z","#,
            r#""from":"4UHC5Q","groups":["peer.x"],"text":"two"}]}}"#,
        ),
    ];
    let _asked = node_saying(&socket, said);
    let ran = watch(home.path(), &socket, &["peer.*"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("the node closed the watch; pick up with --after m-8"),
        "it names the newest it printed: {stderr}"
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
    assert_eq!(
        ask["Watch"]["recent"], 3,
        "and for the latest it names, should it hold none: {ask}"
    );
    assert_eq!(
        ran.status.code(),
        Some(1),
        "it ends as a closed watch: {stderr}"
    );
    assert!(
        stderr.contains("the node holds no message m-7, so the latest 3 come instead"),
        "a message the node doesn't hold is said to be: {stderr}"
    );
    assert!(
        String::from_utf8_lossy(&ran.stdout).contains(r#"{"NotHeld":{"id":"m-7"}}"#),
        "and printed as the node said it"
    );
    assert!(
        !stderr.contains("older than --after"),
        "and not also as a node too old to pick up: {stderr}"
    );
}

/// What `mycelium watch peer.* --recent 3 --after m-7` says on its error
/// stream where the node says `word` before its first messages.
fn told_after(word: &'static str) -> String {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![FIRST_STATE[0], FIRST_STATE[1], word, FIRST_STATE[2]];
    let _asked = node_saying(&socket, said);
    let ran = watch(
        home.path(),
        &socket,
        &["peer.*", "--recent", "3", "--after", "m-7"],
    );
    String::from_utf8_lossy(&ran.stderr).into_owned()
}

// Round 2 of #699: past the most a first state sends, the reader was
// told the node held no message it held.
#[test]
fn a_watch_after_a_message_with_too_many_after_it_says_so() {
    let stderr = told_after(r#"{"NotHeld":{"id":"m-7","more_than":1000}}"#);
    assert!(
        stderr.contains("more than 1000 came after m-7, so the latest 3 come instead"),
        "a reader far behind is told so: {stderr}"
    );
    assert!(
        !stderr.contains("holds no message"),
        "and not that the node doesn't hold it: {stderr}"
    );
}

#[test]
fn a_watch_picked_up_after_a_message_says_nothing_more() {
    let stderr = told_after(r#"{"PickedUp":{"after":"m-7"}}"#);
    assert!(
        !stderr
            .lines()
            .any(|line| line.contains("m-7") && !line.contains("pick up with")),
        "a reader that missed none is told nothing of it: {stderr}"
    );
    // Round 4 of #699: printing nothing after its mark, the watch closed
    // naming none, so its reader started again from the latest.
    assert!(
        stderr.contains("the node closed the watch; pick up with --after m-7"),
        "and the node's close still names its reader's mark: {stderr}"
    );
}

// Round 2 of #699: the order heard isn't kept across a node's start, so
// picking up after a message read from its store can miss one caught up
// late before the start.
#[test]
fn a_watch_picked_up_after_a_message_from_before_the_node_started_says_so() {
    let stderr = told_after(r#"{"PickedUp":{"after":"m-7","stored":true}}"#);
    assert!(
        stderr.contains(
            "the node started after m-7, so one caught up late before it started may not come"
        ),
        "a reader is told what a start can lose: {stderr}"
    );
}

// Round 2 of #699: a line the command couldn't read was said to be the
// node closing the watch, which went on sending.
#[test]
fn a_watch_that_cant_read_what_the_node_says_ends_failed_saying_so() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let said = vec![FIRST_STATE[0], r#"{"NotYetKnown":{}}"#];
    let _asked = node_saying(&socket, said);
    let ran = watch(home.path(), &socket, &["peer.*"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(1), "it ends failed: {stderr}");
    assert!(
        stderr.contains("couldn't read what the node said"),
        "saying it couldn't read the line: {stderr}"
    );
    assert!(
        !stderr.contains("the node closed the watch"),
        "rather than that the node closed it: {stderr}"
    );
}

#[test]
fn a_watch_after_a_message_says_so_when_the_node_is_too_old_to_pick_up() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    // A node older than `after` reads past it and says neither word.
    let _asked = node_saying(&socket, FIRST_STATE.to_vec());
    let ran = watch(
        home.path(),
        &socket,
        &["peer.*", "--recent", "3", "--after", "m-7"],
    );
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("the node can't pick up after m-7, so the latest 3 come instead"),
        "a reader is told it may have missed some: {stderr}"
    );
}

#[test]
fn a_watch_the_node_closes_partway_through_a_line_ends_failed_saying_so() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let listener = UnixListener::bind(&socket).expect("the node's socket");
    std::thread::spawn(move || {
        let Ok((mut client, _)) = listener.accept() else {
            return;
        };
        let mut ask = String::new();
        let _ = BufReader::new(&client).read_line(&mut ask);
        let _ = writeln!(client, "{}", FIRST_STATE[0]);
        // Let go mid-line, as a node dropping a watch fallen behind can.
        let _ = write!(client, r#"{{"SessionsChanged":{{"sess"#);
    });
    let ran = watch(home.path(), &socket, &["peer.*"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(1), "it ends failed: {stderr}");
    assert!(
        stderr.contains("the node closed the watch"),
        "as a closed watch, whatever it was cut off saying: {stderr}"
    );
}
