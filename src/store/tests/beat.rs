//! The beat a reader of the store's changes wakes for presence on: at
//! once where none was handed on just before, and once more as the
//! beat ends, however many came within it, while every other change
//! goes as it is told.

use std::time::Duration;

use serde_json::json;
use tokio::time::{Instant, timeout};

use crate::store::{Change, Changes, Store, memory};

/// The beat, said here as PROTOCOL.md says it.
const BEAT: Duration = Duration::from_millis(500);

/// Writes `session`'s presence, as a session of this machine's does.
fn present(store: &memory::Memory, session: &str) {
    store.start_here(session, json!({ "session": session }), true);
}

/// What `changes` hands on next, which a test waits on no longer than
/// four beats, so a change never handed on fails it rather than holds
/// it for good.
async fn next(changes: &mut Changes) -> Option<Vec<Change>> {
    timeout(BEAT * 4, changes.gathered())
        .await
        .expect("a change is handed on within four beats")
}

/// A store and its changes, a change of presence handed on just now.
async fn handed_one() -> (memory::Memory, Changes) {
    let store = memory::Memory::default();
    let mut changes = store.changes().expect("a memory store tells its changes");
    present(&store, "s0");
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    (store, changes)
}

/// Whether `began` was a beat ago, to the clock's own grain.
fn a_beat_since(began: Instant) -> bool {
    (BEAT..BEAT + Duration::from_millis(2)).contains(&began.elapsed())
}

/// Home's node was woken five times a second by its sessions' writes on
/// 6 December, each wake judging every session and reading each link's
/// living ones: however many come within a beat, they are one wake.
#[tokio::test(start_paused = true)]
async fn changes_of_presence_within_the_beat_are_handed_on_once_as_it_ends() {
    let (store, mut changes) = handed_one().await;
    let began = Instant::now();
    for session in ["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10"] {
        present(&store, session);
    }
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert!(a_beat_since(began), "handed on as the beat ends");
    assert!(
        timeout(BEAT * 4, changes.gathered()).await.is_err(),
        "and once, however many came"
    );
}

#[tokio::test(start_paused = true)]
async fn a_message_goes_at_once_though_a_change_of_presence_is_held() {
    let (store, mut changes) = handed_one().await;
    let began = Instant::now();
    present(&store, "s1");
    store.send_here("m1", json!({}));
    present(&store, "s2");
    assert_eq!(
        next(&mut changes).await,
        Some(vec![Change::Message("m1".to_owned())])
    );
    assert_eq!(
        began.elapsed(),
        Duration::ZERO,
        "a message waits on no beat"
    );
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert!(
        a_beat_since(began),
        "and what was held goes as the beat ends"
    );
}

/// A rescan has presence read whole, so nothing held is owed after it.
#[tokio::test(start_paused = true)]
async fn a_rescan_stands_for_a_change_of_presence_held() {
    let (store, mut changes) = handed_one().await;
    let began = Instant::now();
    present(&store, "s1");
    store.overflow();
    assert_eq!(next(&mut changes).await, Some(vec![Change::Rescan]));
    assert_eq!(began.elapsed(), Duration::ZERO, "a rescan waits on no beat");
    assert!(
        timeout(BEAT * 4, changes.gathered()).await.is_err(),
        "the one held went with it"
    );
}

/// The node and each link wait on their changes in a `select!`, which
/// drops the wait whenever another arm is taken.
#[tokio::test(start_paused = true)]
async fn a_wait_dropped_within_the_beat_loses_no_change_held() {
    let (store, mut changes) = handed_one().await;
    let began = Instant::now();
    present(&store, "s1");
    assert!(
        timeout(BEAT / 2, changes.gathered()).await.is_err(),
        "held until the beat ends"
    );
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert!(
        a_beat_since(began),
        "by the beat it came in, not the wait's"
    );
}

/// Nothing waits where nothing was handed on just before, so a lone
/// write, as a session's first is, is acted on as it is told; nor does
/// one told a beat after the last.
#[tokio::test(start_paused = true)]
async fn a_lone_change_of_presence_is_handed_on_at_once() {
    let store = memory::Memory::default();
    let mut changes = store.changes().expect("a memory store tells its changes");
    let began = Instant::now();
    present(&store, "s0");
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert_eq!(
        began.elapsed(),
        Duration::ZERO,
        "the first waits on nothing"
    );
    tokio::time::advance(BEAT).await;
    let later = Instant::now();
    present(&store, "s1");
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert_eq!(later.elapsed(), Duration::ZERO, "nor one a beat after");
}

/// A reader ends as its store stops telling, and must not end owed a
/// change it was never handed.
#[tokio::test(start_paused = true)]
async fn a_change_of_presence_held_as_the_store_stops_telling_is_the_last_told() {
    let (store, mut changes) = handed_one().await;
    present(&store, "s1");
    drop(store);
    assert_eq!(next(&mut changes).await, Some(vec![Change::Presence]));
    assert_eq!(changes.gathered().await, None);
}
