//! What a shut launcher's watch hears through a running node of a
//! session whose presence moves: nothing while it moves only what a
//! harness says as the session works, and one line, holding the
//! session as it stands, once it moves a field the launcher reads
//! shut.

use super::*;

/// What the session `id` says on kestrel at `at`, titled `title`,
/// each field a harness moves as a session works saying `moving`.
fn working(id: &str, title: &str, moving: &str, at: &str) -> Value {
    json!({
        "session": id, "addresses": [id.to_uppercase()], "groups": [],
        "busy": true, "state": "working", "title": title, "at": at,
        "changed": moving, "signsSince": moving, "waits": [moving],
        "trees": [moving], "events": [{"what": moving}],
        "strip": {"now": moving},
    })
}

// 8 December 2026: a shut launcher on a home of five hundred
// presences heard 46 lines a minute and read nothing of what had
// moved, since a harness had come to say six fields its digest held.
// The digest's own tests move each on a record made by hand, and the
// watch's own move a step alone; this moves the six as a harness
// does, through a node, on a watch asked as the shell asks one.
#[tokio::test]
async fn a_shut_launchers_watch_hears_nothing_of_what_a_session_says_as_it_works() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let socket = dir.path().join("skiff").join("work.sock");
    let store = Memory::default();
    let (_stop, _node) = alone(&store, "skiff", &socket);
    let mut shut = Speaking::greeted(&socket).await;
    let at = jiff::Timestamp::now().to_string();
    let put = |id: &str, title: &str, moving: &str| {
        store
            .put_presence(id, "kestrel", &working(id, title, moving, &at))
            .expect("the presence is kept");
    };
    shut.ask(json!({"id": 4, "ask": "watch", "kind": "session", "when": ["told"]}))
        .await;
    let stood = shut.next().await;
    assert_eq!(stood["records"], json!([]), "no session runs yet");
    put("there", "one", "first");
    shut.next().await;
    put("beside", "other", "first");
    shut.next().await;

    // Both work on; one of them is then titled anew.
    put("beside", "other", "second");
    put("there", "one", "second");
    put("there", "two", "third");
    let retitled = shut.next().await;
    let changed = retitled["changed"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    assert_eq!(
        changed.len(),
        1,
        "the one retitled is sent alone, the other's work held back: {retitled}"
    );
    assert_eq!(
        (
            &changed[0]["key"],
            &changed[0]["presence"]["title"],
            &changed[0]["presence"]["changed"],
            &changed[0]["presence"]["strip"]["now"]
        ),
        (
            &json!("session:there"),
            &json!("two"),
            &json!("third"),
            &json!("third")
        ),
        "and no line came of its own work before its title moved: {retitled}"
    );
}
