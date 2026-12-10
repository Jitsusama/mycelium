//! The tests of a recall that reaches past its machine: a session
//! the record shows on another machine is asked of that machine,
//! over the link that reaches it, and what it answers is merged
//! with this machine's reader's under one bound.
//!
//! The link here is one tern dialled, so it runs apart from the
//! node and is handed each ask as a line: the lines are spelt as
//! JSON, as a link of any build reads and writes them.

use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

use super::recalled::{line, reader_saying, recalls, seeks, skiff_keeping, socket_in};
use super::*;

/// The end of a link tern dialled, as skiff's node hands it asks.
struct Tern {
    lines: tokio::io::Lines<BufReader<OwnedReadHalf>>,
    writing: OwnedWriteHalf,
}

impl Tern {
    /// The end of a link tern dialled to the node at `socket`, which
    /// says it carries a recall only where `recalls`.
    async fn carrying(socket: &Path, recalls: bool) -> Self {
        let (link, procs, state) = (
            socket.to_owned(),
            procs_of(socket),
            socket.with_file_name("state"),
        );
        let stream = tokio::task::spawn_blocking(move || {
            carried::as_end_while(&procs, &state, "tern", || {
                use std::io::{Read, Write};
                let mut stream =
                    std::os::unix::net::UnixStream::connect(&link).expect("the link connects");
                stream
                    .set_read_timeout(Some(PATIENCE))
                    .expect("a wait is set");
                let mut carry = json!({"Carry": {"machine": "tern", "reopens": true}});
                if recalls {
                    carry["Carry"]["recalls"] = json!(true);
                }
                writeln!(stream, "{carry}").expect("it asks to carry");
                // A byte at a time, so no line the node hands it
                // after is read here and lost.
                let (mut answered, mut one) = (Vec::new(), [0_u8; 1]);
                while stream.read(&mut one).expect("the node answers") == 1 && one[0] != b'\n' {
                    answered.push(one[0]);
                }
                assert_eq!(
                    serde_json::from_slice::<Value>(&answered).ok(),
                    Some(json!({"Ok": "Carrying"})),
                    "the link carries tern's asks"
                );
                stream
            })
        })
        .await
        .expect("the link's end");
        stream
            .set_nonblocking(true)
            .expect("it is read as it comes");
        let stream = UnixStream::from_std(stream).expect("a stream of this runtime's");
        let (reading, writing) = stream.into_split();
        let lines = BufReader::new(reading).lines();
        Self { lines, writing }
    }

    /// The next recall the node hands this link, as its line.
    async fn handed(&mut self) -> Value {
        loop {
            let line = tokio::time::timeout(PATIENCE, self.lines.next_line())
                .await
                .expect("the link is handed a recall in time")
                .expect("the link reads")
                .expect("the node keeps its link");
            let handed: Value = serde_json::from_str(&line).expect("a line handed is JSON");
            if handed["asked"].get("Recall").is_some() {
                return handed;
            }
        }
    }

    /// Answers `handed` as tern's end would, with `reply`.
    async fn answers(&mut self, handed: &Value, reply: Value) {
        let line = format!("{}\n", json!({"ask": handed["ask"], "reply": reply}));
        self.writing
            .write_all(line.as_bytes())
            .await
            .expect("the link answers");
    }
}

/// Keeps each of `ids` in `store` as a session tern runs, and waits
/// until the node at `socket` lists the last.
async fn on_tern(store: &Memory, socket: &Path, ids: &[&'static str]) {
    let at = jiff::Timestamp::now().to_string();
    for id in ids {
        let far = json!({"session": id, "addresses": [], "groups": [],
                         "busy": true, "state": "working", "at": at});
        store
            .put_presence(id, "tern", &far)
            .expect("tern's session is kept");
    }
    listed(socket.to_owned(), ids.last().expect("a session")).await;
}

/// What tern found of the session `id`: one line, `text`.
fn found(id: &str, text: &str) -> Value {
    json!({"id": id, "lines": [line(1, text)], "older": 0})
}

/// The answer the node `client` asked gives to the recall it was
/// asked, once tern's link, handed its part, answers `reply`; with
/// what the link was handed.
async fn answered_with(client: &mut Speaking, tern: &mut Tern, reply: Value) -> (Value, Value) {
    let handed = tokio::select! {
        biased;
        handed = tern.handed() => handed,
        answered = client.next() => panic!("answered with tern asked nothing: {answered}"),
    };
    tern.answers(&handed, reply).await;
    (client.next().await, handed)
}

/// Asks the node `client` speaks to a recall of `sessions`, waiting
/// thirty seconds, and does not wait for its answer.
async fn asks(client: &mut Speaking, sessions: Value) {
    let ask = json!({"id": 2, "ask": "recall", "sessions": sessions, "most": 20, "within": 30_000});
    client.ask(ask).await;
}

/// Why `answered` leaves the session `id` unread.
fn why<'a>(answered: &'a Value, id: &str) -> &'a Value {
    &answered["unread_why"][id]
}

// The person's search found nothing a session on a room wrote (the
// person's own words, 10 December 2026): the node asked its own
// reader, and a room's logs lie on the room.
#[tokio::test]
async fn a_session_on_another_machine_is_asked_of_it_over_its_link_and_merged_as_asked() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let near = json!({"recalled": [found("s-a", "a near tide")], "unread": []});
    reader_saying(dir.path(), &near.to_string());
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    on_tern(&store, &socket, &["s-far", "s-farther"]).await;

    let sessions = json!([seeks("s-far"), seeks("s-a"), seeks("s-farther")]);
    asks(&mut client, sessions).await;
    // Tern answers its two in its own order, and one more nobody
    // asked it.
    let far = json!({"Ok": {"Recalled": {"recalled": [
        found("s-farther", "a farther tide"),
        found("s-unasked", "nobody asked"),
        found("s-far", "a far tide"),
    ], "unread": [], "unread_why": {}}}});
    let (answered, handed) = answered_with(&mut client, &mut tern, far).await;
    assert_eq!(
        handed["asked"],
        json!({"Recall": {"asked": {"most": 20, "within": 29_750, "sessions": [
            {"id": "s-far", "all": ["tide"], "any": []},
            {"id": "s-farther", "all": ["tide"], "any": []},
        ]}}}),
        "tern is asked its own sessions, once for both, as the node read them, and to \
         be done a little sooner than the asker waits"
    );
    assert_eq!(
        (&answered["recalled"], &answered["unread"]),
        (
            &json!([
                found("s-far", "a far tide"),
                found("s-a", "a near tide"),
                found("s-farther", "a farther tide"),
            ]),
            &json!([])
        ),
        "each machine's sessions, in the order asked, and none unasked: {answered}"
    );
}

#[tokio::test]
async fn a_machine_whose_link_carries_no_recall_is_asked_nothing_and_says_so() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let _tern = Tern::carrying(&socket, false).await;
    on_tern(&store, &socket, &["s-far"]).await;

    let answered = recalls(&mut client, json!([seeks("s-far")])).await;
    assert_eq!(
        why(&answered, "s-far"),
        "its machine's build carries no recall",
        "{answered}"
    );
}

// Why another machine left a session unread is said in a line of
// this node's own: what that machine wrote is compared, never
// passed on.
#[tokio::test]
async fn why_another_machine_left_a_session_unread_is_said_in_this_nodes_words() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    let ids = ["s-none", "s-odd", "s-shape", "s-out", "s-ok"];
    on_tern(&store, &socket, &ids).await;

    let sessions: Vec<Value> = ids.iter().map(|id| seeks(id)).collect();
    asks(&mut client, json!(sessions)).await;
    let nobody = json!({"entry": "e1", "nth": 1, "who": "nobody", "text": "tide"});
    let far = json!({"Ok": {"Recalled": {
        "recalled": [found("s-ok", "a far tide"),
                     {"id": "s-shape", "lines": [nobody], "older": 0}],
        "unread": ["s-none", "s-odd"],
        "unread_why": {"s-none": "no reader here", "s-odd": "a line\nof tern's own"},
    }}});
    let (answered, _) = answered_with(&mut client, &mut tern, far).await;
    assert_eq!(
        answered["recalled"],
        json!([found("s-ok", "a far tide")]),
        "{answered}"
    );
    assert_eq!(
        answered["unread_why"],
        json!({
            "s-none": "no reader on its machine",
            "s-odd": "unread on its machine",
            "s-shape": "its answer was out of shape on its machine",
            "s-out": "unread on its machine",
        }),
        "each in a line this node knows, and nothing tern wrote: {answered}"
    );
}

#[tokio::test]
async fn a_machine_that_refuses_a_recall_leaves_its_sessions_unread_and_the_log_says_so_once() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    on_tern(&store, &socket, &["s-far"]).await;
    let before = crate::lines::said().len();

    let its_maker = "only the machine that made this one is answered what its sessions wrote";
    for (refusal, said) in [
        (
            its_maker,
            "its machine answers only the machine that made it",
        ),
        (
            its_maker,
            "its machine answers only the machine that made it",
        ),
        ("tern has\nwords of its own", "refused by its machine"),
        (
            "four recalls asked over links are being read here already",
            "its machine is reading four recalls already",
        ),
    ] {
        asks(&mut client, json!([seeks("s-far")])).await;
        let far = json!({"Err": refusal});
        let (answered, _) = answered_with(&mut client, &mut tern, far).await;
        assert_eq!(
            (&answered["unread"], why(&answered, "s-far")),
            (&json!(["s-far"]), &json!(said)),
            "{refusal:?}: {answered}"
        );
    }
    let said: Vec<_> = crate::lines::said().into_iter().skip(before).collect();
    let refused = |why: &str| {
        let line = format!(
            "recall: \"tern\" refused the search of what its sessions wrote that this \
             machine asked over its link, so they are answered as unread, {why:?}; said once"
        );
        said.iter().filter(|said| said.ends_with(&line)).count()
    };
    assert_eq!(
        (
            refused("its machine answers only the machine that made it"),
            refused("refused by its machine")
        ),
        (1, 1),
        "each kind of refusal is said once for its machine: {said:?}"
    );
    assert!(
        !said.iter().any(|said| said.contains("words of its own")),
        "and none of tern's words: {said:?}"
    );
}

// A portal asks again and again. One ask stands on a machine's link
// at a time: the next that names the machine is answered at once
// that it is being asked, and puts nothing on its link.
#[tokio::test]
async fn a_machine_being_asked_a_recall_is_asked_no_second_until_it_answers() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    on_tern(&store, &socket, &["s-far"]).await;

    asks(&mut client, json!([seeks("s-far")])).await;
    let first = tern.handed().await;
    let mut other = Speaking::greeted(&socket).await;
    let second = recalls(&mut other, json!([seeks("s-far")])).await;
    assert_eq!(
        why(&second, "s-far"),
        "its machine is being asked already",
        "{second}"
    );
    let far = json!({"Ok": {"Recalled": {"recalled": [found("s-far", "a far tide")],
                                          "unread": [], "unread_why": {}}}});
    tern.answers(&first, far.clone()).await;
    let answered = client.next().await;
    assert_eq!(
        answered["recalled"],
        json!([found("s-far", "a far tide")]),
        "the first is answered: {answered}"
    );
    // Its turn is let go, and tern was handed one ask for the two.
    asks(&mut client, json!([seeks("s-far")])).await;
    let (again, handed) = answered_with(&mut client, &mut tern, far).await;
    assert_eq!(
        (
            &again["recalled"],
            handed["ask"].as_u64() > first["ask"].as_u64()
        ),
        (&json!([found("s-far", "a far tide")]), true),
        "and one asked after is asked of tern again: {again}"
    );
}

#[tokio::test]
async fn a_machine_that_answers_nothing_in_the_asks_wait_leaves_its_sessions_unread() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    on_tern(&store, &socket, &["s-far"]).await;

    let ask = json!({"id": 2, "ask": "recall", "sessions": [seeks("s-far")], "within": 400});
    client.ask(ask).await;
    let handed = tokio::select! {
        biased;
        handed = tern.handed() => handed,
        answered = client.next() => panic!("answered with tern asked nothing: {answered}"),
    };
    assert_eq!(
        handed["asked"]["Recall"]["asked"]["within"], 150,
        "tern is told to be done sooner than the asker waits"
    );
    let answered = client.next().await;
    assert_eq!(
        why(&answered, "s-far"),
        "its machine answered nothing in time",
        "{answered}"
    );
}

// Two machines that each answer within a mebibyte are cut to one
// together: the bound is on what the asker is told.
#[tokio::test]
async fn a_mebibyte_of_text_bounds_what_every_machine_answered_together() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    // Each line 400 characters of three bytes: 24,000 bytes a
    // session, so 43 sessions fit whole under 1,048,576 and 13 lines
    // of the 44th, whichever machine each is on.
    let text = "\u{20ac}".repeat(400);
    let lines: Vec<Value> = (0..20).map(|nth| line(nth, &text)).collect();
    let whole = |id: &str| json!({"id": id, "lines": lines, "older": 0});
    let near: Vec<String> = (10..42).map(|nth| format!("s-near-{nth}")).collect();
    let far: Vec<&'static str> = (10..42)
        .map(|nth| &*Box::leak(format!("s-far-{nth}").into_boxed_str()))
        .collect();
    let said: Vec<Value> = near.iter().map(|id| whole(id)).collect();
    reader_saying(
        dir.path(),
        &json!({"recalled": said, "unread": []}).to_string(),
    );
    let store = Memory::default();
    let (mut client, _node) = skiff_keeping(dir.path(), &store).await;
    let socket = socket_in(dir.path());
    let mut tern = Tern::carrying(&socket, true).await;
    on_tern(&store, &socket, &far).await;

    // Asked turn about: one here, one on tern.
    let ids: Vec<&str> = (near.iter().map(String::as_str).zip(far.iter().copied()))
        .flat_map(|(near, far)| [near, far])
        .collect();
    let sessions: Vec<Value> = ids.iter().map(|id| seeks(id)).collect();
    asks(&mut client, json!(sessions)).await;
    let there: Vec<Value> = far.iter().map(|id| whole(id)).collect();
    let reply = json!({"Ok": {"Recalled": {"recalled": there, "unread": [], "unread_why": {}}}});
    let (answered, _) = answered_with(&mut client, &mut tern, reply).await;
    let told = answered["recalled"].as_array().expect("what is recalled");
    assert_eq!(
        (told.len(), &told[42], &told[43]),
        (
            44,
            &whole(ids[42]),
            &json!({"id": ids[43], "lines": lines[..13], "older": "more"})
        ),
        "43 sessions whole, then the lines of the next that fit, said to hold more"
    );
    assert_eq!(
        (
            &answered["unread"],
            why(&answered, ids[44]),
            why(&answered, ids[45])
        ),
        (
            &json!(ids[44..]),
            &json!("past a mebibyte of text"),
            &json!("past a mebibyte of text")
        ),
        "and each session after it is unread, whichever machine answered it"
    );
}
