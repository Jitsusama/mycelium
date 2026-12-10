//! A recall the other end asks: what this machine's sessions wrote,
//! handed to its node for the machine that made it and for no other.
//!
//! Until 10 December 2026 the person's search found nothing a
//! session on a room wrote, since no link carried the ask to the
//! machine a session runs on. A room's end now hands its maker's ask
//! to the room's node, one at a time for a link, and takes the
//! node's answer only within a bound. The frame and the node's
//! request are spelt here as lines, as an end of any build reads
//! them.

use super::*;

/// What the other end asks of one session, as the node reads it.
fn sought() -> Value {
    json!({"sessions": [{"id": "s-harbour", "all": ["tide"], "any": []}],
           "most": 3, "within": 900})
}

/// The frame that asks [`sought`] as the ask numbered `ask`, a line.
fn asking(ask: u64) -> String {
    format!("{}\n", json!({"Recall": {"ask": ask, "asked": sought()}}))
}

/// What skiff's node found, as it answers a recall.
fn found() -> Value {
    json!({"recalled": [{"id": "s-harbour", "older": 0, "lines": [
               {"entry": "e1", "nth": 1, "who": "person", "text": "the tide turns at six"}]}],
           "unread": [], "unread_why": {}})
}

/// A node at `socket` that tells of each line it is asked, as JSON,
/// and answers each with the line `said`, once `go` lets it where
/// one is given: a node still reading until then.
fn recalling_node(
    socket: &std::path::Path,
    said: String,
    go: Option<Arc<tokio::sync::Notify>>,
) -> mpsc::UnboundedReceiver<Value> {
    let listener = tokio::net::UnixListener::bind(socket).expect("the node listens");
    let (heard, asks) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (reading, mut writing) = stream.into_split();
            let Ok(Some(line)) = BufReader::new(reading).lines().next_line().await else {
                continue;
            };
            let _ = heard.send(serde_json::from_str(&line).expect("a request is JSON"));
            if let Some(go) = &go {
                go.notified().await;
            }
            let _ = writing.write_all(said.as_bytes()).await;
        }
    });
    asks
}

/// Skiff, a room kestrel made, its link opened by `carrier` and its
/// node answering each ask with the line `said`: what its end says,
/// where it is told, and what its node hears.
async fn skiff_recalling(
    carrier: Carrier,
    dir: &std::path::Path,
    said: String,
    go: Option<Arc<tokio::sync::Notify>>,
) -> (
    FarLines,
    WriteHalf<DuplexStream>,
    mpsc::UnboundedReceiver<Value>,
) {
    let kept = dir.join("room");
    std::fs::create_dir_all(&kept).expect("its folder");
    let starting = steering(&kept);
    let asks = recalling_node(&starting.node, said, go);
    let (lines, far) = skiff_opened_by(carrier, &kept, starting).await;
    (lines, far, asks)
}

/// What skiff answers the ask numbered `ask`, as JSON.
async fn answered(lines: &mut FarLines, ask: u64) -> Value {
    let reply = started_for(lines, &[ask]).await.remove(&ask);
    serde_json::to_value(reply.expect("answered")).expect("a reply is JSON")
}

#[tokio::test]
async fn a_recall_its_maker_asks_is_handed_to_a_rooms_node_and_its_answer_goes_back() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let said = format!("{}\n", json!({"Ok": {"Recalled": found()}}));
    let (mut lines, mut far, mut asks) =
        skiff_recalling(Carrier::Maker, dir.path(), said, None).await;
    far.write_all(asking(1).as_bytes()).await.expect("it asks");
    assert_eq!(
        answered(&mut lines, 1).await,
        json!({"Ok": {"Recalled": found()}}),
        "what its node found goes back as it said it"
    );
    assert_eq!(
        asks.try_recv().ok(),
        Some(json!({"Recall": {"from": "kestrel", "asked": sought(),
                               "proven": true, "made": true}})),
        "its node is asked what the other end asked, told which machine asks and that a \
         key proved it the one that made this one"
    );
}

// What a session wrote is the person's. A room beside this one, a
// machine that made no room, an end no key proved, and an end this
// machine's record doesn't name as its maker are each answered
// nothing, and this machine's node is never asked for them.
#[tokio::test]
async fn a_recall_is_handed_on_for_no_end_but_the_machine_a_room_vouches_made_it() {
    let why = "skiff says what its sessions wrote only to the machine that made it, over a \
               link a key a hand pinned proved, which this one isn't";
    for (carrier, other) in [
        (Carrier::Sibling, "tern"),
        (Carrier::Peer, "osprey"),
        (Carrier::Unkeyed, "kestrel"),
        (Carrier::Line, "kestrel"),
        (Carrier::Another, "kestrel"),
        (Carrier::Unread, "kestrel"),
        (Carrier::Unkept, "kestrel"),
        (Carrier::WayPinned, "kestrel"),
    ] {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let said = format!("{}\n", json!({"Ok": {"Recalled": found()}}));
        let before = crate::lines::said().len();
        let (mut lines, mut far, mut asks) = skiff_recalling(carrier, dir.path(), said, None).await;
        let both = format!("{}{}", asking(1), asking(2));
        far.write_all(both.as_bytes()).await.expect("it asks");
        let answers = started_for(&mut lines, &[1, 2]).await;
        for (ask, reply) in answers {
            assert_eq!(
                reply,
                Err(why.to_owned()),
                "{carrier:?}: ask {ask} is refused"
            );
        }
        assert!(
            asks.try_recv().is_err(),
            "{carrier:?}: its node is asked nothing"
        );
        let refused = format!(
            "{other} asked what this machine's sessions wrote, refused: {why}; said once a \
             reason while this link stands"
        );
        let said: Vec<_> = crate::lines::said().into_iter().skip(before).collect();
        let lines = said.iter().filter(|line| line.ends_with(&refused));
        assert_eq!(
            lines.count(),
            1,
            "{carrier:?}: its log says who was refused, and why, once for the two: {said:?}"
        );
    }
}

// The other end chooses how often it asks, and each ask runs a
// reader over every log it names: a second while the first is being
// read is refused at once, never held to wait behind it.
#[tokio::test]
async fn a_second_recall_over_a_link_is_refused_while_its_first_is_being_read() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let said = format!("{}\n", json!({"Ok": {"Recalled": found()}}));
    let go = Arc::new(tokio::sync::Notify::new());
    let (mut lines, mut far, mut asks) =
        skiff_recalling(Carrier::Maker, dir.path(), said, Some(Arc::clone(&go))).await;
    far.write_all(asking(1).as_bytes()).await.expect("it asks");
    let heard = tokio::time::timeout(PATIENCE, asks.recv()).await;
    assert!(
        heard.is_ok_and(|heard| heard.is_some()),
        "the first is read"
    );
    far.write_all(asking(2).as_bytes())
        .await
        .expect("it asks again");
    assert_eq!(
        answered(&mut lines, 2).await,
        json!({"Err": "skiff is reading a recall this link asked already"}),
        "the second is refused while the first is read"
    );
    assert!(asks.try_recv().is_err(), "and its node is asked no second");
    go.notify_one();
    assert_eq!(
        answered(&mut lines, 1).await,
        json!({"Ok": {"Recalled": found()}}),
        "the first is answered as its node said"
    );
    // Its turn is let go as it is answered, so the next is read.
    far.write_all(asking(3).as_bytes())
        .await
        .expect("it asks after");
    let heard = tokio::time::timeout(PATIENCE, asks.recv()).await;
    assert!(
        heard.is_ok_and(|heard| heard.is_some()),
        "one asked after the first was answered is handed on"
    );
}

// A node's answer is taken only within a bound, before it is read
// as anything: a line past four mebibytes is refused whole.
#[tokio::test]
async fn a_nodes_answer_to_a_recall_past_its_longest_is_refused_unread() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let long = "t".repeat(4 * 1024 * 1024);
    let said = format!(
        "{}\n",
        json!({"Ok": {"Recalled": {"recalled": [], "unread": [long], "unread_why": {}}}})
    );
    let (mut lines, mut far, _asks) = skiff_recalling(Carrier::Maker, dir.path(), said, None).await;
    far.write_all(asking(1).as_bytes()).await.expect("it asks");
    assert_eq!(
        answered(&mut lines, 1).await,
        json!({"Err": "skiff's node answered more than a recall's answer holds"}),
        "an answer past the longest is refused"
    );
}

// The node's own refusal goes back in its words, cut to a length,
// and anything that is no answer to a recall is said to be none.
#[tokio::test]
async fn a_nodes_refusal_of_a_recall_goes_back_cut_and_another_answer_is_no_answer() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let said = format!("{}\n", json!({"Err": "n".repeat(900)}));
    let (mut lines, mut far, _asks) = skiff_recalling(Carrier::Maker, dir.path(), said, None).await;
    far.write_all(asking(1).as_bytes()).await.expect("it asks");
    assert_eq!(
        answered(&mut lines, 1).await,
        json!({"Err": "n".repeat(200)}),
        "its node's refusal goes back, its first two hundred letters"
    );
    let dir = tempfile::tempdir().expect("a temporary folder");
    let (mut lines, mut far, _asks) =
        skiff_recalling(Carrier::Maker, dir.path(), BRAKED.to_owned(), None).await;
    far.write_all(asking(1).as_bytes()).await.expect("it asks");
    assert_eq!(
        answered(&mut lines, 1).await,
        json!({"Err": "skiff's node answered what is no answer to a recall"}),
        "an answer to something else is no answer to a recall"
    );
}
