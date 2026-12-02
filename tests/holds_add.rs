//! `mycelium holds add` as its own process, against a node standing in
//! that refuses the session its program resumes: it asks the node first
//! and starts nothing, so a terminal moving a session into a hold never
//! starts a second pi beside one still live. A node that can't be asked,
//! or is too old to know the ask, never blocks the move.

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

/// A node at `socket` answering one ask with the line `said`, telling the
/// line it was asked.
fn node_saying(socket: &Path, said: String) -> mpsc::Receiver<String> {
    let mut line = said;
    line.push('\n');
    node_sending(socket, line.into_bytes())
}

/// A node at `socket` answering one ask with the bytes `sent`, telling
/// the line it was asked.
fn node_sending(socket: &Path, sent: Vec<u8>) -> mpsc::Receiver<String> {
    let listener = UnixListener::bind(socket).expect("the node's socket");
    let (telling, told) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok((client, _)) = listener.accept() else {
            return;
        };
        let mut ask = String::new();
        let _ = BufReader::new(&client).read_line(&mut ask);
        let _ = telling.send(ask);
        let _ = (&client).write_all(&sent);
    });
    told
}

/// `mycelium holds add` with `args`, asking the node at `socket`, its
/// home `home`.
fn holds_add(home: &Path, socket: &Path, args: &[&str]) -> Output {
    let folder = home.to_str().expect("a home named in UTF-8");
    holds(
        home,
        socket,
        &[&["add", "--detached", "--folder", folder, "--"][..], args].concat(),
    )
}

/// `mycelium holds` with `words`, asking the node at `socket`, its home
/// `home`.
fn holds(home: &Path, socket: &Path, words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mycelium"))
        .args(["--realm", "work", "--socket"])
        .arg(socket)
        .arg("holds")
        .args(words)
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home.join("r"))
        .env("XDG_STATE_HOME", home.join("s"))
        .output()
        .expect("mycelium runs")
}

/// That `ran` started its hold: it ended well and printed the hold's id.
fn started(ran: &Output) {
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "the hold starts: {stderr}");
    assert!(
        !String::from_utf8_lossy(&ran.stdout).trim().is_empty(),
        "and its id is printed: {stderr}"
    );
}

/// That `ran` was refused, saying `why`, and started nothing.
fn refused(ran: &Output, why: &str) {
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(1), "the hold is refused: {stderr}");
    assert!(stderr.contains(why), "and says why: {stderr}");
    assert!(
        ran.stdout.is_empty(),
        "no hold's id is printed, since none started: {}",
        String::from_utf8_lossy(&ran.stdout)
    );
}

// Round council-20261202T074252358-000003: nothing showed the way most
// holds go, a node letting the hold start.
#[test]
fn a_hold_the_node_lets_start_starts_and_says_nothing_of_it() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let asked = node_saying(&socket, serde_json::json!({ "Ok": "MayHold" }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        !stderr.contains("unjudged"),
        "a judged hold says nothing: {stderr}"
    );
    // Round council-20261202T100852211-000009: it passed as well where
    // the node was never asked.
    let ask = asked.try_recv().expect("the node was asked");
    assert!(ask.contains("MayHold"), "of the hold: {ask}");
}

// Round council-20261202T100852211-000009: a program resuming nothing
// is held without asking, so a node that would refuse it isn't heeded.
#[test]
fn a_hold_resuming_no_session_starts_without_asking_the_node() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let asked = node_saying(&socket, serde_json::json!({ "Err": REFUSED }).to_string());
    let ran = holds_add(home.path(), &socket, &["true"]);
    started(&ran);
    assert!(asked.try_recv().is_err(), "the node isn't asked");
}

// Round council-20261202T100852211-000009: a script naming its session
// through a variable was judged by the variable's name, and started
// without a word.
#[test]
fn a_hold_naming_its_session_through_the_shell_says_it_starts_unjudged() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_saying(&socket, serde_json::json!({ "Ok": "MayHold" }).to_string());
    let ran = holds_add(
        home.path(),
        &socket,
        &["sh", "-c", "S=s-1; exec true --session \"$S\""],
    );
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("names a session its shell works out, so it starts unjudged"),
        "it says so: {stderr}"
    );
}

// Round council-20261202T125115712-000011: a session its shell works
// out was said to start unjudged before the node was asked, which could
// still refuse it.
#[test]
fn a_hold_naming_its_session_through_the_shell_the_node_refuses_says_nothing_of_starting() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_saying(&socket, serde_json::json!({ "Err": REFUSED }).to_string());
    let ran = holds_add(
        home.path(),
        &socket,
        &["sh", "-c", "S=s-1; exec true --session \"$S\""],
    );
    refused(&ran, REFUSED);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(!stderr.contains("unjudged"), "nothing starts: {stderr}");
}

// Round council-20261202T125115712-000011: only an answer that can't be
// read was tested, not a node that hung up giving none.
#[test]
fn a_hold_whose_node_hangs_up_starts_unjudged_and_says_so() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_sending(&socket, Vec::new());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains(
            "the node can't be asked of a hold's sessions (the node hung up), so this one \
             starts unjudged"
        ),
        "a node gone mid-ask never blocks a move, and it says so: {stderr}"
    );
}

// Round council-20261202T125115712-000011: words that may resume a
// session, read as one whole word, as another program's script is, were
// held unjudged without a word.
#[test]
fn a_hold_whose_words_may_resume_a_session_it_cant_read_says_it_starts_unjudged() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let ran = holds_add(
        home.path(),
        &socket,
        &["true", "-c", "exec pi --session s-1"],
    );
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("may resume a session in words it can't read, so this one starts unjudged"),
        "it says so: {stderr}"
    );
}

// Round council-20261202T125115712-000011: a refusal while another start
// or ask judged the session said to wait for it to end, though it may
// have, and the hold only waits for that judgement.
#[test]
fn a_hold_of_a_session_being_judged_is_told_to_add_it_again_shortly() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let why = "s-1 is being reopened on skiff already";
    let _asked = node_saying(&socket, serde_json::json!({ "Err": why }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    refused(&ran, why);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("add the hold again in a minute"),
        "it says what to do: {stderr}"
    );
    assert!(
        !stderr.contains("once it has ended"),
        "and needs nothing to end: {stderr}"
    );
}

// Round council-20261202T125115712-000011: a parked hold pointed at a
// live session was woken on it unjudged.
#[test]
fn a_hold_pointed_again_at_a_session_the_node_refuses_is_left_as_it_was() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let asked = node_saying(&socket, serde_json::json!({ "Err": REFUSED }).to_string());
    let ran = holds(
        home.path(),
        &socket,
        &["h-0", "again", "--", "true", "--session", "s-1"],
    );
    refused(&ran, REFUSED);
    let ask = asked.recv_timeout(PATIENCE).expect("the node is asked");
    assert!(ask.contains("MayHold"), "of the hold: {ask}");
}

// Round council-20261202T100852211-000009: an answer that isn't UTF-8
// came back as another kind of error, and let the hold start.
#[test]
fn a_hold_whose_answer_isnt_text_is_refused() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_sending(&socket, b"{\"Ok\": \xff}\n".to_vec());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    refused(&ran, "its answer can't be read");
}

// Round council-20261202T074252358-000003: every refusal was told to wait
// for its session to end, though the node refuses for its own reasons too.
#[test]
fn a_hold_the_node_refuses_for_its_own_reasons_isnt_told_to_wait_for_its_session() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let why = "the sessions on skiff weren't judged again within 60 s, so who may reopen \
               what can't be told yet; ask again";
    let _asked = node_saying(&socket, serde_json::json!({ "Err": why }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    refused(&ran, why);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        !stderr.contains("once it has ended"),
        "nothing need end for it: {stderr}"
    );
}

// Round council-20261202T074252358-000003: an answer that arrived but
// couldn't be read was taken as no node, and the hold started.
#[test]
fn a_hold_whose_answer_cant_be_read_is_refused() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_saying(&socket, "not a reply".to_owned());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    refused(&ran, "its answer can't be read");
}

// Round council-20261202T074252358-000003: any answer the node gave let
// the hold start, though only `MayHold` says it may.
#[test]
fn a_hold_the_node_answers_otherwise_is_refused() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let _asked = node_saying(&socket, serde_json::json!({ "Ok": "Present" }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    refused(&ran, "not whether it may");
}

// Round council-20261202T074252358-000003: a resume naming no session,
// as `pi --continue`, started without a word, though it may reopen one
// still live.
#[test]
fn a_hold_resuming_a_session_it_doesnt_name_starts_unjudged_and_says_so() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    // Only pi's own `--continue` resumes one, so pi is named, after a
    // `true` that ends the script before it.
    let ran = holds_add(
        home.path(),
        &socket,
        &["sh", "-c", "exec true; pi --continue"],
    );
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("resumes a session it doesn't name, so this one starts unjudged"),
        "it says so: {stderr}"
    );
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
        stderr.contains("once it has ended or been closed, add the hold again"),
        "and what to do, as a session parked never ends by itself: {stderr}"
    );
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

#[test]
fn a_hold_starts_unjudged_where_no_node_answers() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("the node can't be asked of a hold's sessions (no node answers at "),
        "a node gone never blocks a move, and it says so: {stderr}"
    );
}

#[test]
fn a_hold_starts_unjudged_where_the_node_is_too_old_to_judge_it() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    let old = "not a request: unknown variant `MayHold`, expected one of `Machines`";
    let _asked = node_saying(&socket, serde_json::json!({ "Err": old }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    started(&ran);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert!(
        stderr.contains("the node can't judge a hold's sessions, so this one starts unjudged"),
        "an old node never blocks a move, and it says so: {stderr}"
    );
}

#[test]
fn a_hold_the_node_cant_read_is_refused_rather_than_taken_as_an_old_node() {
    let home = tempfile::tempdir().expect("a home");
    let socket = home.path().join("work.sock");
    // A node that knows MayHold but couldn't read this one's words.
    let misread = "not a request: invalid type: string, expected a sequence";
    let _asked = node_saying(&socket, serde_json::json!({ "Err": misread }).to_string());
    let ran = holds_add(home.path(), &socket, &["true", "--session", "s-1"]);
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        ran.status.code(),
        Some(1),
        "only a node that doesn't know the ask lets it start: {stderr}"
    );
    assert!(stderr.contains(misread), "and says why: {stderr}");
}
