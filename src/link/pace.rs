//! How fast a node's links send in bulk: one byte rate shared by every
//! link of the node, so links catching up together never fill the
//! machine's uplink.
//!
//! On 27 November a node restarted and its links to about ten cloud
//! machines each sent the other end every message it lacked as fast as
//! the pipe took them, for about 15 minutes, filling a 10.8 Mbit/s
//! uplink; the model relay on the same uplink went from 1 to 3
//! connection resets a minute to about 40. What a link owes in bulk (the
//! messages a catch-up offers, and what it says of the quests it shares)
//! now waits in [`Owed`] and crosses a frame at a time as [`Pace`] lets
//! it, between the link's other work. What a person or a session waits
//! on (asks, answers, lends, runs' output, presence, a new message) never
//! waits on the pace, so pacing never slows a model call or a run.
//!
//! The pace is a generic cell rate: each frame sent pushes the time the
//! pace is next free on by its bytes over the rate, and a frame may go
//! once that time is no more than [`BURST`] ahead of now. Two links
//! asking at once on two threads may each send one frame past it, so the
//! rate holds to within a frame for each link. The links waiting on it
//! take turns by the bytes each has sent ([`Share`]), so one owing a
//! week of messages never makes another owing a few wait behind it.
//!
//! What a link owes holds a message as its id alone, but a file's piece
//! as its body, so a link holds at most [`QUEUED_AT_MOST`] bytes of
//! bodies and answers the other end's asks for files only as they go.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

use super::{Frame, Say};
use crate::client::Client;
use crate::wire::{Request, Response};

/// What every link of a node sends in bulk at most together, in bits a
/// second, unless the node is told otherwise: 2 Mbit/s, which leaves
/// most of a 10 Mbit/s uplink to what people and sessions wait on.
pub const BULK_BITS_A_SECOND: u64 = 2_000_000;

/// How far ahead of the rate the links may send at once, so a few frames
/// sent together after a quiet while don't each wait their turn.
const BURST: Duration = Duration::from_millis(250);

/// The bytes of files' bodies a link holds owed at most before it waits
/// to answer asks for more, so an end asked for many files, or by an
/// older end for a large one whole, never holds them all at once. One
/// answer may pass it by its own size, since a file asked for whole can't
/// be sent in part.
pub(super) const QUEUED_AT_MOST: usize = 4 << 20;

/// A byte rate shared by every link given a clone of it.
#[derive(Clone, Debug)]
pub struct Pace {
    /// The rate's bucket and the links' turns at it; none for a pace that
    /// never holds anything back.
    shared: Option<Arc<Shared>>,
}

#[derive(Debug)]
struct Shared {
    bucket: Mutex<Bucket>,
    /// Woken as a share sends or stops waiting, so one waiting behind it
    /// looks again at whose turn it is.
    turned: Notify,
}

#[derive(Debug)]
struct Bucket {
    bytes_a_second: u64,
    free_at: Instant,
    /// The bytes each share has sent, by its number, lifted as it begins
    /// to wait to `least`, so a link that was quiet doesn't take the pace
    /// for itself to make up what it never asked for.
    sent: HashMap<u64, u64>,
    /// The shares waiting for a turn now.
    waiting: HashSet<u64>,
    /// The bytes the share whose turn it last was had sent before it.
    least: u64,
    /// The number the next share takes.
    next: u64,
}

/// Whether a share waiting may send now.
enum Turn {
    Now,
    /// Its turn, once the pace is free then.
    At(Instant),
    /// Not its turn, while a share waiting has sent fewer bytes.
    Behind,
}

impl Bucket {
    fn sent_by(&self, share: u64) -> u64 {
        self.sent.get(&share).copied().unwrap_or(self.least)
    }

    fn turn(&mut self, share: u64, now: Instant) -> Turn {
        let sent = self.sent_by(share);
        if self.waiting.iter().any(|other| self.sent_by(*other) < sent) {
            return Turn::Behind;
        }
        if self.free_at > now + BURST {
            return Turn::At(self.free_at - BURST);
        }
        self.least = sent;
        Turn::Now
    }
}

impl Pace {
    /// A pace of `bits_a_second` for every link it is given to together;
    /// none, which holds nothing back, for 0.
    #[must_use]
    pub fn at_most(bits_a_second: u64) -> Self {
        let bytes_a_second = bits_a_second / 8;
        Self {
            shared: (bytes_a_second > 0).then(|| {
                Arc::new(Shared {
                    bucket: Mutex::new(Bucket {
                        bytes_a_second,
                        free_at: Instant::now(),
                        sent: HashMap::new(),
                        waiting: HashSet::new(),
                        least: 0,
                        next: 0,
                    }),
                    turned: Notify::new(),
                })
            }),
        }
    }

    /// A pace that holds nothing back, for a link with no node behind it.
    #[must_use]
    pub fn unpaced() -> Self {
        Self { shared: None }
    }

    /// The pace the node on `socket` keeps its links to, for a link SSH
    /// started, which runs apart from it, asked within `within`. A node
    /// that doesn't answer, as one too old to know the ask, leaves the
    /// default, [`BULK_BITS_A_SECOND`], said in the link's log.
    #[must_use]
    pub fn of_node(socket: &Path, within: Duration) -> Self {
        let asked = Client::connect_within(socket, within)
            .and_then(|mut client| client.ask(&Request::BulkPace));
        match asked {
            Ok(Ok(Response::BulkPace(bits_a_second))) => Self::at_most(bits_a_second),
            Ok(Ok(_)) => Self::of_default("it answered something else"),
            Ok(Err(refused)) => Self::of_default(&refused),
            Err(error) => Self::of_default(&error.to_string()),
        }
    }

    fn of_default(why: &str) -> Self {
        eprintln!(
            "the node didn't say the pace its links send in bulk at ({why}), so this link \
             keeps to {BULK_BITS_A_SECOND} bits a second"
        );
        Self::at_most(BULK_BITS_A_SECOND)
    }

    /// The bits a second this pace lets go, 0 for one that holds nothing
    /// back.
    #[must_use]
    pub fn bits_a_second(&self) -> u64 {
        self.shared
            .as_ref()
            .map_or(0, |shared| lock(shared).bytes_a_second * 8)
    }

    /// A link's share of the pace, which takes its turn with the others.
    #[must_use]
    pub fn share(&self) -> Share {
        let number = self.shared.as_ref().map_or(0, |shared| {
            let mut bucket = lock(shared);
            bucket.next += 1;
            bucket.next
        });
        Share {
            pace: self.clone(),
            number,
        }
    }
}

/// A link's share of its node's pace. The links waiting take turns by the
/// bytes each has sent, the fewest first, so one owing a week of messages
/// leaves another owing a few, or a file's pieces, half the pace rather
/// than a frame for each of its own, however large. Only a link waiting
/// counts, so one stuck in a write never holds the rest back.
#[derive(Debug)]
pub struct Share {
    pace: Pace,
    number: u64,
}

impl Share {
    /// Waits until the pace lets another frame go, and it is this link's
    /// turn. Nothing is taken from the pace by waiting, so it is cancel
    /// safe, as `select!` needs.
    pub async fn ready(&self) {
        let Some(shared) = &self.pace.shared else {
            return;
        };
        let _waiting = Waiting::begin(shared, self.number);
        loop {
            let turned = shared.turned.notified();
            tokio::pin!(turned);
            turned.as_mut().enable();
            let turn = lock(shared).turn(self.number, Instant::now());
            match turn {
                Turn::Now => return,
                Turn::At(at) => tokio::time::sleep_until(at).await,
                Turn::Behind => turned.await,
            }
        }
    }

    /// Takes `bytes` sent from the pace, which pushes on when it is next
    /// free for every link sharing it, and counts them as this link's.
    pub fn spend(&self, bytes: usize) {
        let Some(shared) = &self.pace.shared else {
            return;
        };
        {
            let mut bucket = lock(shared);
            let now = Instant::now();
            let taken = taken_by(bytes, bucket.bytes_a_second);
            bucket.free_at = bucket.free_at.max(now) + taken;
            let sent = bucket.sent_by(self.number);
            let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
            bucket.sent.insert(self.number, sent.saturating_add(bytes));
        }
        shared.turned.notify_waiters();
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        if let Some(shared) = &self.pace.shared {
            lock(shared).sent.remove(&self.number);
        }
    }
}

/// A share counted as waiting for its turn, until it is dropped, as it is
/// when the wait ends or is cancelled.
struct Waiting<'a> {
    shared: &'a Shared,
    number: u64,
}

impl<'a> Waiting<'a> {
    fn begin(shared: &'a Shared, number: u64) -> Self {
        let mut bucket = lock(shared);
        let sent = bucket.sent_by(number).max(bucket.least);
        bucket.sent.insert(number, sent);
        bucket.waiting.insert(number);
        Self { shared, number }
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        lock(self.shared).waiting.remove(&self.number);
        self.shared.turned.notify_waiters();
    }
}

/// How long `bytes` take at `bytes_a_second`.
fn taken_by(bytes: usize, bytes_a_second: u64) -> Duration {
    let nanos = u128::try_from(bytes)
        .unwrap_or(u128::MAX)
        .saturating_mul(1_000_000_000)
        / u128::from(bytes_a_second.max(1));
    Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
}

/// The bucket, whose every change is a whole assignment, so one a
/// panicking holder left is still whole.
fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, Bucket> {
    shared.bucket.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One thing a link owes the other end in bulk.
#[derive(Debug)]
pub(super) enum Owing {
    /// A message a catch-up offered, by its id, read from the store only
    /// as it goes, so a week of messages owed holds only their ids.
    Message(String),
    /// A frame said already, such as a share, kept in order with the rest.
    Frame(Box<Frame>),
}

/// The bytes of a file's body `frame` holds, which a link counts against
/// [`QUEUED_AT_MOST`].
fn body_of(frame: &Frame) -> usize {
    match frame {
        Frame::Share(
            Say::Piece { body, .. }
            | Say::File {
                body: Some(body), ..
            },
        ) => body.len(),
        _ => 0,
    }
}

/// Whether `owing` is a share, or a start or carry owed behind shares,
/// which go ahead of a catch-up's messages ([`Owed::behind_shares`]).
fn goes_first(owing: &Owing) -> bool {
    matches!(
        owing,
        Owing::Frame(owed)
            if matches!(**owed, Frame::Share(_) | Frame::Start { .. } | Frame::Carry { .. })
    )
}

/// What a link owes the other end in bulk, in the order it was owed.
#[derive(Debug, Default)]
pub(super) struct Owed {
    owing: VecDeque<Owing>,
    /// The messages among them, so a catch-up owing one already owed
    /// doesn't owe it twice.
    messages: HashSet<String>,
    /// How many frames are owed, so a frame that must cross in order with
    /// them goes behind them.
    frames: usize,
    /// Whether a catch-up owes messages still owed, so the link counts
    /// itself caught up only once they have gone.
    catching: bool,
    /// Whether this end's machine has handed over, said only once nothing
    /// is owed: the other end lets the machine go as it hears it.
    handing_over: bool,
    /// The bytes of files' bodies owed.
    bodies: usize,
    /// The other end's asks for files, waiting to be answered until the
    /// bodies owed fall below [`QUEUED_AT_MOST`], in the order asked.
    asked: VecDeque<Say>,
}

impl Owed {
    /// Whether nothing is owed, nor any ask for a file waits.
    pub(super) fn is_empty(&self) -> bool {
        self.owing.is_empty() && self.asked.is_empty()
    }

    /// Keeps the other end's ask for a file, `say`, to answer in turn.
    pub(super) fn ask(&mut self, say: Say) {
        self.asked.push_back(say);
    }

    /// The first ask for a file waiting, while the bodies owed leave room
    /// to answer it.
    pub(super) fn answerable(&mut self) -> Option<Say> {
        if self.bodies >= QUEUED_AT_MOST {
            return None;
        }
        self.asked.pop_front()
    }

    /// Marks a catch-up as having owed what it lacked, and says whether
    /// it is caught up already, owing no message.
    pub(super) fn caught_up(&mut self) -> bool {
        self.catching = true;
        self.drained()
    }

    /// Whether the messages a catch-up owed have all gone since it was
    /// last asked, which it says once.
    pub(super) fn drained(&mut self) -> bool {
        let drained = self.catching && self.messages.is_empty();
        self.catching &= !drained;
        drained
    }

    /// Owes the message `id`, unless it is owed already, and says whether
    /// it is owed now and wasn't before.
    pub(super) fn message(&mut self, id: String) -> bool {
        let owed = self.messages.insert(id.clone());
        if owed {
            self.owing.push_back(Owing::Message(id));
        }
        owed
    }

    /// Owes the handover, said once all owed before and since has gone.
    pub(super) fn hand_over(&mut self) {
        self.handing_over = true;
    }

    /// Whether the handover is owed and nothing else is, which it says
    /// once.
    pub(super) fn handover_due(&mut self) -> bool {
        let due = self.handing_over && self.is_empty();
        self.handing_over &= !due;
        due
    }

    /// Owes `frame`, behind everything owed before it.
    pub(super) fn frame(&mut self, frame: Frame) {
        self.frames += 1;
        self.bodies += body_of(&frame);
        self.owing.push_back(Owing::Frame(Box::new(frame)));
    }

    /// Owes `frame` behind the shares owed, and the starts and carries
    /// owed behind them, all moved ahead of every message and other
    /// frame owed, or hands it back to go at once where none is owed: a
    /// carried session's start must find its quest's files said, and
    /// need wait on nothing else, a whole catch-up's messages included,
    /// while the starts keep the order they were asked in.
    pub(super) fn behind_shares(&mut self, frame: Frame) -> Option<Frame> {
        if !self.owing.iter().any(goes_first) {
            return Some(frame);
        }
        let (mut first, rest): (VecDeque<Owing>, VecDeque<Owing>) = std::mem::take(&mut self.owing)
            .into_iter()
            .partition(goes_first);
        self.frames += 1;
        self.bodies += body_of(&frame);
        first.push_back(Owing::Frame(Box::new(frame)));
        first.extend(rest);
        self.owing = first;
        None
    }

    /// The first thing owed, taken off.
    pub(super) fn next(&mut self) -> Option<Owing> {
        let next = self.owing.pop_front()?;
        match &next {
            Owing::Message(id) => {
                self.messages.remove(id);
            }
            Owing::Frame(frame) => {
                self.frames -= 1;
                self.bodies -= body_of(frame);
            }
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_pace_lets_a_burst_go_and_then_holds_to_its_rate() {
        // 8,000 bits a second is 1,000 bytes a second.
        let pace = Pace::at_most(8_000).share();
        let began = Instant::now();
        pace.ready().await;
        pace.spend(250);
        pace.ready().await;
        assert_eq!(began.elapsed(), Duration::ZERO, "its burst goes at once");
        pace.spend(1_000);
        pace.ready().await;
        assert_eq!(
            began.elapsed(),
            Duration::from_millis(1_000),
            "and then each byte waits its turn"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_pace_of_nothing_holds_nothing_back() {
        let began = Instant::now();
        for pace in [Pace::unpaced().share(), Pace::at_most(0).share()] {
            pace.spend(1 << 30);
            pace.ready().await;
        }
        assert_eq!(began.elapsed(), Duration::ZERO);
    }

    /// Sends `frames` frames of `bytes` each as `share` lets them, and
    /// answers when the last went.
    async fn sent_through(share: Share, frames: usize, bytes: usize) -> Instant {
        for _ in 0..frames {
            share.ready().await;
            share.spend(bytes);
        }
        Instant::now()
    }

    // Round 1 of the pacing's review: links took a frame each from the
    // pace however large, so one sending a file's pieces, or a week of
    // long messages, left another owing a few short ones waiting about as
    // long as itself.
    #[tokio::test(start_paused = true)]
    async fn links_take_turns_by_bytes_so_the_smaller_finishes_first() {
        // 64,000 bits a second is 8,000 bytes a second.
        let pace = Pace::at_most(64_000);
        let began = Instant::now();
        let large = tokio::spawn(sent_through(pace.share(), 10, 8_000));
        let small = tokio::spawn(sent_through(pace.share(), 8, 1_000));
        let small = small.await.expect("the small link sends") - began;
        let large = large.await.expect("the large link sends") - began;
        assert!(
            small < Duration::from_secs(3),
            "its 8,000 bytes go beside the large link's first two frames, not its eighth: {small:?}"
        );
        // The last frame goes once all before it, 80,000 bytes, have
        // taken their ten seconds, less the burst.
        assert_eq!(
            large,
            Duration::from_millis(9_750),
            "the rate holds for both together"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_link_not_waiting_holds_no_other_back() {
        let pace = Pace::at_most(64_000);
        let _quiet = pace.share();
        let busy = pace.share();
        let began = Instant::now();
        sent_through(busy, 3, 8_000).await;
        assert_eq!(
            began.elapsed(),
            Duration::from_millis(1_750),
            "a link that has sent nothing, but isn't waiting, takes no turn"
        );
    }

    #[test]
    fn a_message_owed_twice_is_sent_once_in_its_first_place() {
        let mut owed = Owed::default();
        owed.message("1-WREN01-1-1".to_owned());
        owed.frame(Frame::HandedOver);
        owed.message("1-WREN01-1-1".to_owned());
        assert!(
            !owed.caught_up(),
            "a catch-up owing a message isn't caught up"
        );
        assert!(matches!(owed.next(), Some(Owing::Message(_))));
        assert!(owed.drained(), "until it has gone");
        assert!(!owed.drained(), "which is said once");
        assert!(matches!(owed.next(), Some(Owing::Frame(_))));
        assert!(owed.next().is_none(), "owed once");
        assert!(
            owed.message("1-WREN01-1-1".to_owned()),
            "owed again once sent"
        );
        assert!(matches!(owed.next(), Some(Owing::Message(_))));
    }

    #[test]
    fn a_handover_is_due_only_once_nothing_is_owed() {
        let mut owed = Owed::default();
        assert!(!owed.handover_due(), "none is owed");
        owed.message("1-WREN01-1-1".to_owned());
        owed.hand_over();
        assert!(!owed.handover_due(), "a message is owed before it");
        owed.next();
        owed.message("1-WREN01-1-2".to_owned());
        assert!(!owed.handover_due(), "and one owed since");
        owed.next();
        assert!(owed.handover_due(), "once all have gone");
        assert!(!owed.handover_due(), "said once");
    }

    #[test]
    fn what_waits_behind_shares_goes_with_them_ahead_of_all_else_owed() {
        let mut owed = Owed::default();
        assert!(
            owed.behind_shares(Frame::Update { ask: 1 }).is_some(),
            "with no share owed it goes at once"
        );
        owed.frame(Frame::Ended {
            session: "WREN01".to_owned(),
        });
        assert!(
            owed.behind_shares(Frame::Update { ask: 2 }).is_some(),
            "nor does an owed end hold it back"
        );
        owed.message("1-WREN01-1-1".to_owned());
        owed.frame(piece(10));
        owed.message("1-WREN01-1-2".to_owned());
        assert!(owed.behind_shares(Frame::Update { ask: 3 }).is_none());
        let order: Vec<&str> = std::iter::from_fn(|| owed.next())
            .map(|owing| kind(&owing))
            .collect();
        assert_eq!(
            order,
            ["share", "asked", "ended", "message", "message"],
            "it follows the share it waits on, ahead of every message owed"
        );
    }

    #[test]
    fn starts_behind_shares_keep_the_order_they_were_asked_in() {
        let mut owed = Owed::default();
        owed.message("1-WREN01-1-1".to_owned());
        owed.frame(piece(10));
        assert!(owed.behind_shares(start(1)).is_none());
        owed.message("1-WREN01-1-2".to_owned());
        owed.frame(piece(10));
        assert!(owed.behind_shares(start(2)).is_none());
        let order: Vec<String> = std::iter::from_fn(|| owed.next())
            .map(|owing| match &owing {
                Owing::Frame(frame) => match **frame {
                    Frame::Start { ask, .. } => format!("start {ask}"),
                    _ => kind(&owing).to_owned(),
                },
                Owing::Message(_) => kind(&owing).to_owned(),
            })
            .collect();
        assert_eq!(
            order,
            ["share", "start 1", "share", "start 2", "message", "message"],
            "each start follows the shares asked before it, in turn"
        );
    }

    /// What `owing` is, in a word.
    fn kind(owing: &Owing) -> &'static str {
        match owing {
            Owing::Message(_) => "message",
            Owing::Frame(frame) => match **frame {
                Frame::Ended { .. } => "ended",
                Frame::Share(_) => "share",
                _ => "asked",
            },
        }
    }

    /// A start asked as `ask`, of a bare `pi`.
    fn start(ask: u64) -> Frame {
        Frame::Start {
            ask,
            start: crate::wire::Start {
                work: crate::placement::Work {
                    needs: Vec::new(),
                    prefers: Vec::new(),
                    tolerates: Vec::new(),
                    may_wait: false,
                    lasts: None,
                    fence: None,
                },
                folder: None,
                strict: false,
                command: vec!["pi".to_owned()],
                may_cost: false,
                carries: false,
                once: None,
            },
        }
    }

    /// A file's piece holding `bytes` of body.
    fn piece(bytes: usize) -> Frame {
        Frame::Share(Say::Piece {
            quest: "QEST-20261030-SKIFF1".to_owned(),
            file: "README.md".to_owned(),
            state: crate::share::settle::State::default(),
            at: 0,
            len: 1 << 30,
            body: "a".repeat(bytes),
            mode: None,
            packed: None,
        })
    }

    /// An ask for a file.
    fn want(file: &str) -> Say {
        Say::Want {
            quest: "QEST-20261030-SKIFF1".to_owned(),
            file: file.to_owned(),
            at: Some(0),
        }
    }

    // Round 1 of the pacing's review: what a link owed held every file's
    // body it was asked for, with no bound, until each went at the pace.
    #[test]
    fn asks_for_files_wait_while_the_bodies_owed_fill_their_room() {
        let mut owed = Owed::default();
        owed.ask(want("one"));
        assert_eq!(owed.answerable(), Some(want("one")), "room for its body");
        owed.frame(piece(QUEUED_AT_MOST));
        owed.ask(want("two"));
        assert_eq!(owed.answerable(), None, "no room while a body fills it");
        assert!(!owed.is_empty(), "the ask is owed");
        owed.handing_over = true;
        owed.next();
        assert!(!owed.handover_due(), "and holds a handover back");
        assert_eq!(owed.answerable(), Some(want("two")), "until it has gone");
    }

    /// The pace a link would ask of a node that answers its one ask with
    /// `reply`, a line of JSON.
    fn asked_of_a_node_replying(reply: &'static str) -> Pace {
        use std::io::{BufRead, Write};
        let dir = tempfile::tempdir().expect("a temporary folder");
        let socket = dir.path().join("node.sock");
        let node = std::os::unix::net::UnixListener::bind(&socket).expect("a socket binds");
        let answering = std::thread::spawn(move || {
            let (mut stream, _) = node.accept().expect("the link connects");
            let mut asked = String::new();
            std::io::BufReader::new(stream.try_clone().expect("a stream clones"))
                .read_line(&mut asked)
                .expect("the link asks");
            writeln!(stream, "{reply}").expect("the node replies");
            asked
        });
        let pace = Pace::of_node(&socket, Duration::from_secs(5));
        let asked = answering.join().expect("the node answers");
        assert_eq!(asked.trim_end(), r#""BulkPace""#, "what the link asks");
        pace
    }

    // Round 1 of the pacing's review: a link SSH started kept to 2 Mbit/s
    // whatever its node was told, as SSH lets no flag through to it.
    #[test]
    fn a_link_ssh_started_keeps_to_the_pace_its_node_says() {
        let pace = asked_of_a_node_replying(r#"{"Ok":{"BulkPace":64000}}"#);
        assert_eq!(pace.bits_a_second(), 64_000);
        let unpaced = asked_of_a_node_replying(r#"{"Ok":{"BulkPace":0}}"#);
        assert_eq!(unpaced.bits_a_second(), 0, "0 holds nothing back");
    }

    #[test]
    fn a_node_too_old_to_say_its_pace_leaves_the_default() {
        let pace =
            asked_of_a_node_replying(r#"{"Err":"not a request: unknown variant `BulkPace`"}"#);
        assert_eq!(pace.bits_a_second(), BULK_BITS_A_SECOND);
        let dir = tempfile::tempdir().expect("a temporary folder");
        let gone = Pace::of_node(&dir.path().join("node.sock"), Duration::from_secs(5));
        assert_eq!(
            gone.bits_a_second(),
            BULK_BITS_A_SECOND,
            "nor a node not there"
        );
    }
}
