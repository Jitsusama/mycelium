//! What a link offers once the other end's Have says where its list
//! begins: only what neither of the other end's lists names, never a
//! message cut for being older than a list.

use super::*;

/// A minute, in milliseconds.
const MINUTE: i64 = 60 * 1000;

/// Skiff's store, last linked with kestrel an hour ago, holding a
/// message sent each of `ago` minutes ago, and their ids, oldest first.
fn skiff_holding(ago: &[i64]) -> (Memory, Vec<String>) {
    let skiff = Memory::default();
    skiff
        .mark_linked("kestrel", now() - 60 * MINUTE)
        .expect("a memory store marks");
    let ids: Vec<String> = ago
        .iter()
        .enumerate()
        .map(|(n, ago)| recent(ago * MINUTE + 1000, "WREN01", n))
        .collect();
    for id in &ids {
        said(&skiff, id, "@HARB01");
    }
    (skiff, ids)
}

/// Runs skiff's end of a link on `skiff`, says kestrel's hello and
/// `then`, and answers the far end's lines and its writer, kept so skiff
/// doesn't take kestrel as gone.
async fn kestrel_says(
    skiff: &Memory,
    then: Vec<Frame>,
) -> (
    tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
    WriteHalf<DuplexStream>,
) {
    let (near, far) = tokio::io::duplex(1 << 16);
    let _skiff_end = end(skiff, "skiff", near);
    let (far_reading, mut far_writing) = tokio::io::split(far);
    let mut frames = vec![Frame::Hello(realm("kestrel").hello())];
    frames.extend(then);
    says(&mut far_writing, &frames).await;
    (BufReader::new(far_reading).lines(), far_writing)
}

/// Kestrel's Have, listing `messages` and saying its list begins `ago`
/// minutes ago, or nowhere, as an older end's does.
fn have(messages: &[String], ago: Option<i64>) -> Frame {
    Frame::Have {
        messages: messages.to_vec(),
        since: ago.map(|ago| now() - ago * MINUTE),
        living: Some(Vec::new()),
    }
}

/// The ids of the messages among `heard`, in the order they crossed.
fn offered(heard: Vec<Frame>) -> Vec<String> {
    heard
        .into_iter()
        .filter_map(|frame| match frame {
            Frame::Message { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

/// Whether `frame` is the message `id`.
fn is_message(frame: &Frame, id: &str) -> bool {
    matches!(frame, Frame::Message { id: said, .. } if said == id)
}

// Round 1 of the pacing's review: a Have's start cut every message sent
// before it, so one that reached skiff late, from a third machine or a
// slow writer, with an id from before kestrel's list began, never
// crossed, though kestrel never held it.
#[tokio::test]
async fn a_message_sent_before_the_other_ends_list_and_never_listed_still_crosses() {
    let (skiff, ids) = skiff_holding(&[30, 20, 0]);
    let [listed, late, newer] = <[String; 3]>::try_from(ids).expect("three");
    let then = vec![
        have(&[], Some(10)),
        Frame::HaveEarlier {
            messages: vec![listed],
        },
    ];
    let (mut lines, _kestrel) = kestrel_says(&skiff, then).await;
    let heard = heard_until(&mut lines, |frame| is_message(frame, &late)).await;
    assert_eq!(
        offered(heard),
        [newer, late],
        "kestrel lists the oldest as held, so only the other two cross"
    );
}

// An end that says where its list begins but sends no second list, as
// the review's first round left one, is offered all within reach once a
// keep has passed, rather than having what it never listed cut.
#[tokio::test(start_paused = true)]
async fn an_end_that_never_lists_what_it_held_before_is_offered_it_after_a_keep() {
    let (skiff, ids) = skiff_holding(&[30, 20, 0]);
    let (mut lines, _kestrel) = kestrel_says(&skiff, vec![have(&[], Some(10))]).await;
    let heard = heard_within(&mut lines, 3 * KEEP_EVERY, |frame| {
        is_message(frame, &ids[1])
    })
    .await;
    assert_eq!(
        offered(heard),
        [ids[2].clone(), ids[0].clone(), ids[1].clone()],
        "the newest at once, and the two before kestrel's list after the keep"
    );
}

#[tokio::test]
async fn an_end_offers_an_older_end_everything_within_its_own_reach() {
    let (skiff, ids) = skiff_holding(&[30, 0]);
    let (mut lines, _kestrel) = kestrel_says(&skiff, vec![have(&[], None)]).await;
    let heard = heard_until(&mut lines, |frame| is_message(frame, &ids[1])).await;
    assert_eq!(
        offered(heard),
        ids,
        "a Have that says nowhere its list begins is taken as today"
    );
}

// Each end reads its reach on its own, so kestrel, whose record of the
// last link is older, reaches back two hours where skiff reaches one:
// skiff lists what it holds from kestrel's start up to its own, so
// kestrel offers only what skiff lacks of those.
#[tokio::test]
async fn an_end_lists_what_it_holds_from_the_other_ends_earlier_start() {
    let (skiff, ids) = skiff_holding(&[150, 90, 30]);
    let (mut lines, _kestrel) = kestrel_says(&skiff, vec![have(&[], Some(120))]).await;
    let heard = heard_until(&mut lines, |frame| {
        matches!(frame, Frame::HaveEarlier { .. })
    })
    .await;
    assert_eq!(
        heard.last(),
        Some(&Frame::HaveEarlier {
            messages: vec![ids[1].clone()],
        }),
        "only the one sent between kestrel's start and skiff's reach"
    );
}
