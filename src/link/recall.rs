//! A recall of what this machine's sessions wrote: the other end's
//! ask, handed to this machine's node.
//!
//! The person's portal searches what sessions wrote, and until 10
//! December 2026 it found nothing a session on a room wrote: a node
//! asks its own machine's reader, and no link carried the ask to the
//! machine a session runs on. The node of the person's machine now
//! asks each machine its record shows a session on, over the link
//! that reaches it ([`super::Frame::Recall`]), and that machine's end
//! hands the ask to its own node, which runs its reader and answers.
//!
//! What a session wrote is the person's, so an end hands the ask on
//! only for the machine it vouches made this one, and its node reads
//! that again for itself. One ask is read at a time for a link, the
//! node is waited on no longer than its longest ask and a little, and
//! its answer is taken only within a bound, before it is read as
//! anything.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use super::{End, Frame};
use crate::store::Store;
use crate::wire::{RecallFor, Reply, Request, Response};

/// What an end that doesn't say it hands a recall on is too old to
/// do, as its asker is told ([`super::cannot_carry`]).
pub(super) const CANNOT: &str = "be asked what its sessions wrote";

/// What a link that doesn't say it carries a recall is too old to
/// carry, as its asker is told ([`super::carried::Carries`]).
pub(super) const CARRIED: &str = "a recall";

/// Whether `why` is how an ask of `machine` is answered where its
/// link, or its end of it, is too old to carry a recall: words this
/// machine's own link says, which the other end may say too and
/// gain nothing by.
pub(super) fn too_old(machine: &str, why: &str) -> bool {
    why == format!("{machine}'s mycelium is too old to {CANNOT}")
        || why == format!("{machine}'s link here is too old to carry {CARRIED}")
}

/// How a recall asked of another machine went
/// ([`super::starts::Asks::recall`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recalled {
    /// What its node answered: `recalled`, `unread` and
    /// `unread_why`, as that end passed them on. Nothing in it is
    /// held to a shape yet.
    Answered(serde_json::Map<String, Value>),
    /// Its node or its end refused it, or answered something else,
    /// in these words: the other end's, as long as it chose.
    Refused(String),
    /// Its end of the link doesn't vouch that this machine made it,
    /// and says what its sessions wrote to no other.
    NotItsMaker,
    /// No link reaches it now.
    Unreached,
    /// Its link is at rest, and none is dialled for a recall.
    AtRest,
    /// Its link, or its end of it, is too old to carry one.
    TooOld,
    /// It was asked and nothing came: its link dropped, or the time
    /// its asker waits ran out.
    Unanswered,
}

/// What the end of `here` answers a recall from an end it doesn't
/// vouch made its machine.
fn not_its_maker(here: &str) -> String {
    format!(
        "{here} says what its sessions wrote only to the machine that made it, over a link \
         a key a hand pinned proved, which this one isn't"
    )
}

/// Whether `why` is how the end of `machine` refuses a recall from
/// an end it doesn't vouch made it.
pub(super) fn refused_as_no_maker(machine: &str, why: &str) -> bool {
    why == not_its_maker(machine)
}

/// The longest ask an end hands its node, in bytes, as it is written:
/// 64 sessions of eight words of 64 characters fit in less.
const ASK_LONGEST: usize = 256 * 1024;

/// The longest line this machine's node answers a recall in, in
/// bytes, its end counted: a mebibyte of text, each byte written as
/// two at the most, and the fields about its lines. One past it is
/// refused whole and unread.
const ANSWER_LONGEST: usize = 4 * 1024 * 1024;

/// How long this machine's node is waited on to answer one: the
/// longest a recall waits for a reader, and five seconds for its
/// answer to come.
const WITHIN: Duration = Duration::from_secs(35);

/// The most letters of its node's refusal an end passes on.
const REFUSAL_SHOWN: usize = 200;

/// Why an end refuses the other end's recall, each a bit of those it
/// has said in its log while its link stands ([`Held::refused`]):
/// it doesn't vouch that the other end made this machine.
const NOT_ITS_MAKER: u8 = 1;

/// This end runs beside no node to hand the ask to.
const NO_NODE: u8 = 2;

/// The ask is longer than [`ASK_LONGEST`].
const ASKED_LONG: u8 = 4;

/// One this link asked is being read still.
const READING: u8 = 8;

/// What an end keeps of the recalls the other end asks while its
/// link stands.
#[derive(Default)]
pub(super) struct Held {
    /// The reasons it has said in its log that it refused one.
    refused: u8,
    /// Whether one is being read by this machine's node now.
    reading: Arc<AtomicBool>,
}

/// One recall being read for a link, until dropped.
struct Reading(Arc<AtomicBool>);

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The frame that asks the other end, as its ask numbered `ask`,
/// what its machine's sessions wrote of what `asked` names.
pub(super) const fn asks(ask: u64, asked: Value) -> Frame {
    Frame::Recall { ask, asked }
}

impl<S: Store> End<S> {
    /// Hands the other end's recall, numbered `ask`, to this
    /// machine's node, and answers what the node says.
    ///
    /// It is handed on only where this end vouches that the other
    /// end's machine made this one
    /// ([`Self::vouches_for_its_maker`]): a key a hand pinned proved
    /// it, and this machine's record of its maker names it. What it
    /// gives: what a session here wrote is said to the person's own
    /// machine and to no room beside this one, whatever that room
    /// says of itself. The node reads who made it again. Nor is one
    /// handed on that is longer than [`ASK_LONGEST`] as written, or
    /// while another this link asked is being read: the other end
    /// chooses how much it asks and how often, and each ask runs a
    /// reader over every log it names. A refusal is said in this
    /// end's own words and names nothing the asker chose but its
    /// machine, and the log says each reason once while the link
    /// stands.
    pub(super) fn recall(&mut self, ask: u64, asked: Value) {
        let here = &self.here;
        let reading = Arc::clone(&self.recalling.reading);
        let node = if !self.vouches_for_its_maker() {
            Err((NOT_ITS_MAKER, not_its_maker(here)))
        } else if asked.to_string().len() > ASK_LONGEST {
            Err((
                ASKED_LONG,
                format!("{here} takes no recall longer than {ASK_LONGEST} bytes"),
            ))
        } else if let Some(node) = self.node.clone() {
            // Taken last, so one refused for anything else holds no
            // turn.
            if reading.swap(true, Ordering::AcqRel) {
                Err((
                    READING,
                    format!("{here} is reading a recall this link asked already"),
                ))
            } else {
                Ok((node, Reading(reading)))
            }
        } else {
            Err((NO_NODE, format!("{here} is asked a recall over no link")))
        };
        let (node, reading) = match node {
            Ok(node) => node,
            Err((reason, why)) => {
                if self.recalling.refused & reason == 0 {
                    self.recalling.refused |= reason;
                    said!(
                        "{} asked what this machine's sessions wrote, refused: {why}; said \
                         once a reason while this link stands",
                        self.other
                    );
                }
                // The link outlives this call, so its loop is there to send it.
                let _ = self.answering.send((ask, Err(why)));
                return;
            }
        };
        let answering = self.answering.clone();
        let asked = RecallFor {
            from: self.other.clone(),
            asked,
            proven: true,
            made: true,
        };
        let here = here.clone();
        tokio::spawn(async move {
            let reply = tokio::time::timeout(WITHIN, by_node(node, &here, asked)).await;
            let reply = reply.unwrap_or_else(|_| {
                Err(format!(
                    "{here}'s node answered no recall within {} seconds",
                    WITHIN.as_secs()
                ))
            });
            drop(reading);
            // A link that dropped meanwhile has nobody to answer.
            let _ = answering.send((ask, reply));
        });
    }
}

/// Asks the node of `here`, at `node`, the recall `asked`, and gives
/// its answer where it is one to a recall, in a line of at most
/// [`ANSWER_LONGEST`] bytes, and else why none: the node's refusal,
/// its first [`REFUSAL_SHOWN`] letters, or that it answered more than
/// an answer holds, something else, or nothing.
async fn by_node(node: PathBuf, here: &str, asked: RecallFor) -> Reply {
    let unanswered = |error: std::io::Error| format!("{here}'s node didn't answer: {error}");
    let (reading, mut writing) = tokio::net::UnixStream::connect(&node)
        .await
        .map_err(unanswered)?
        .into_split();
    let mut line =
        serde_json::to_string(&Request::Recall(asked)).map_err(|error| error.to_string())?;
    line.push('\n');
    writing
        .write_all(line.as_bytes())
        .await
        .map_err(unanswered)?;
    // A byte past the longest, so a longer line shows as one.
    let most = u64::try_from(ANSWER_LONGEST).unwrap_or(u64::MAX) + 1;
    let mut reading = BufReader::new(reading.take(most));
    let mut said = Vec::new();
    let read = reading.read_until(b'\n', &mut said).await;
    if !read.is_ok_and(|read| read > 0) {
        return Err(format!("{here}'s node stopped answering"));
    }
    // Held to here, since closing it could read to the node as its
    // asker hanging up.
    drop(writing);
    if said.len() > ANSWER_LONGEST {
        return Err(format!(
            "{here}'s node answered more than a recall's answer holds"
        ));
    }
    match serde_json::from_slice::<Reply>(&said) {
        Ok(Ok(Response::Recalled(found))) => Ok(Response::Recalled(found)),
        Ok(Err(why)) => Err(why.chars().take(REFUSAL_SHOWN).collect()),
        _ => Err(format!(
            "{here}'s node answered what is no answer to a recall"
        )),
    }
}
