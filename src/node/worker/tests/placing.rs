//! A sprout's asker placed while a read of what is held stands: the
//! node's thread turns meanwhile, a sprout asked past those being
//! placed is told to ask again, and so is one whose own read is slow,
//! which keeps its turn until that read ends.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustix::fd::OwnedFd;
use rustix::fs::{Mode, OFlags};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use super::super::super::Shared;
use super::reads::{client_of, room_below};
use crate::store::memory::Memory;

/// Makes a FIFO at `path`: a record whose read doesn't end by itself.
fn fifo(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "the FIFO is made");
}

/// Lets go every read of the record at `path`, those waiting and those
/// to come: a far end is opened, which each read waiting for one takes,
/// a plain file that is no record takes the FIFO's place, and the far
/// end is closed, which ends each read.
fn let_go(path: &Path) {
    let flags = OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let far = rustix::fs::open(path, flags, Mode::empty());
    let plain = path.with_extension("plain");
    fs::write(&plain, "").expect("a plain file is written");
    fs::rename(&plain, path).expect("it takes the FIFO's place");
    drop(far);
}

/// A record among a room's holds whose read stands, with a watch on
/// the node's thread. A read holding that thread holds a test's own
/// task too, which runs on it, so nothing in the test could let it go:
/// a thread apart does, once a task on the node's thread hasn't turned
/// for five seconds, and says that it had to.
struct Stood {
    path: PathBuf,
    lapsed: Arc<AtomicBool>,
    turning: JoinHandle<()>,
    _ended: std::sync::mpsc::Sender<()>,
}

impl Stood {
    /// One standing among the holds kept in `held`.
    fn among(held: &Path) -> Self {
        use std::sync::mpsc::RecvTimeoutError::Timeout;
        let path = held.join("0f1f0f1f.json");
        fifo(&path);
        let turns = Arc::new(AtomicU64::new(0));
        let lapsed = Arc::new(AtomicBool::new(false));
        let turning = tokio::spawn({
            let turns = turns.clone();
            async move {
                loop {
                    turns.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
        });
        let (ended, ends) = std::sync::mpsc::channel::<()>();
        std::thread::spawn({
            let (path, lapsed) = (path.clone(), lapsed.clone());
            move || {
                let mut last = (turns.load(Ordering::SeqCst), Instant::now());
                while ends.recv_timeout(Duration::from_millis(50)) == Err(Timeout) {
                    let now = turns.load(Ordering::SeqCst);
                    if now != last.0 {
                        last = (now, Instant::now());
                    } else if last.1.elapsed() > Duration::from_secs(5) {
                        lapsed.store(true, Ordering::SeqCst);
                        let_go(&path);
                        return;
                    }
                }
            }
        });
        Self {
            path,
            lapsed,
            turning,
            _ended: ended,
        }
    }

    /// That the node's thread never stopped turning.
    fn turned(&self) {
        assert!(
            !self.lapsed.load(Ordering::SeqCst),
            "the node's thread turns while what is held is read"
        );
    }

    /// Waits for a read of it to wait, the node's thread turning all
    /// the while, and hands back its far end, held open: the read goes
    /// on until that is dropped.
    async fn read_waits(&self) -> OwnedFd {
        let flags = OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let began = Instant::now();
        loop {
            self.turned();
            // A far end opens only once a read of it waits there.
            if let Ok(far) = rustix::fs::open(&self.path, flags, Mode::empty()) {
                return far;
            }
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "what is held was never read"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Stands another in its place, which a read of the first never
    /// sees: the next to wait there is a read begun since.
    fn again(&self) {
        let next = self.path.with_extension("next");
        fifo(&next);
        fs::rename(&next, &self.path).expect("another takes its place");
    }
}

impl Drop for Stood {
    /// Lets go what may still wait, so no read outlives its test.
    fn drop(&mut self) {
        self.turning.abort();
        let_go(&self.path);
    }
}

/// A sprout asked of `room` by this process, with `folder` if any, on
/// a thread of its own, and what it is answered.
fn sprouting(room: &Shared<Memory>, folder: Option<&str>) -> JoinHandle<Value> {
    let mut client = client_of(room);
    let mut ask = json!({"Sprout": {"words": ["hello"]}});
    if let Some(folder) = folder {
        ask["Sprout"]["folder"] = json!(folder);
    }
    tokio::task::spawn_blocking(move || client.ask(&ask))
}

/// Whether `answer` refuses, in words that hold `saying`.
fn refuses(answer: &Value, saying: &str) -> bool {
    answer["Err"]
        .as_str()
        .is_some_and(|why| why.contains(saying))
}

// ISXEG8 39259cf3 (#713 E): a sprout's asker was placed in its hold,
// and the folder it begins in judged, on the node's one thread: each
// a read of what is held, of the kernel's word of each forebear and
// of the disk, so one that stood held every other ask and the node's
// own work until it was through. Both reads of what is held are shown
// apart from that thread; the folder's own read can't be made to
// stand here, and is read the same way.
#[tokio::test]
async fn a_sprout_asked_here_reads_what_is_held_apart_from_the_nodes_thread() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = room_below(dir.path(), Some("\"fence\""), Some(4242));
    let stood = Stood::among(&room.held);
    let asking = sprouting(&room, Some("/"));
    // The read that finds its hold waits, and the node's thread turns.
    let finding = stood.read_waits().await;
    assert!(!asking.is_finished(), "its ask waits on the read");
    // Another stands there before that read is let go, so the next to
    // wait is the read of its hold's tree.
    stood.again();
    drop(finding);
    let tree = stood.read_waits().await;
    assert!(!asking.is_finished(), "its ask waits on that read too");
    let_go(&stood.path);
    drop(tree);
    let refused = asking.await.expect("the ask's run");
    stood.turned();
    // Judged as before, its session ahead of its folder: the room
    // lists no session in 5e551011, and `/` is no folder of its tree,
    // which is said only once a session is found.
    assert!(
        refuses(&refused, "5e551011, so no cell is there to sprout"),
        "read, it is judged as before: {refused}"
    );
}

// Round 000084: a read that never ends held a thread for good, with
// nothing to bound how many did or to tell the asker. Four are placed
// at once, each read given ten seconds, and a read left standing keeps
// its turn until it ends.
#[tokio::test]
async fn a_sprout_whose_read_stands_is_told_to_ask_again_and_keeps_its_turn() {
    const PAST: &str = "still wait to be placed";
    let dir = tempfile::tempdir().expect("a temporary folder");
    let room = room_below(dir.path(), Some("\"fence\""), Some(4242));
    let stood = Stood::among(&room.held);
    let asks: Vec<JoinHandle<Value>> = (0..6).map(|_| sprouting(&room, None)).collect();
    let far = stood.read_waits().await;
    // Two are past the four being placed and told so at once; the
    // four, once their reads have stood ten seconds.
    let (mut past, mut slow) = (0, 0);
    for asking in asks {
        let refused = asking.await.expect("the ask's run");
        if refuses(&refused, PAST) {
            past += 1;
        } else if refuses(&refused, "what is held here was slow to read") {
            slow += 1;
        } else {
            panic!("each is told to ask again: {refused}");
        }
        assert!(refuses(&refused, "ask again"), "{refused}");
    }
    stood.turned();
    assert_eq!((past, slow), (2, 4), "four are placed at once");
    // Their reads stand yet, and keep their turns.
    let refused = sprouting(&room, None).await.expect("the ask's run");
    assert!(refuses(&refused, PAST), "the turns are held: {refused}");
    // Let go, the turns come back, and a sprout is judged as before.
    let_go(&stood.path);
    drop(far);
    let began = Instant::now();
    let judged = loop {
        let answer = sprouting(&room, None).await.expect("the ask's run");
        if !refuses(&answer, PAST) {
            break answer;
        }
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "the turns never came back: {answer}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    stood.turned();
    assert!(
        refuses(&judged, "so no cell is there to sprout"),
        "its turn had, it is judged as before: {judged}"
    );
}
