//! A link's lines, each no longer than the most one may be.
//!
//! A link is a stream of lines, each a frame, and the other end chooses
//! how long each is. Read to its end however long, a line that never
//! ended had this end keep all the other sent of it, and its first line
//! comes before any membership has admitted the end that sends it. So
//! each line is read to a most length, and one past it ends the reading
//! in an error that says so: the link ends as it does at any read that
//! fails, and its failure, said where a link's is, says why.
//!
//! The first line, the hello, is held to [`HELLO_MOST`], and each after
//! it to [`LINE_MOST`]. The reading doesn't know when its link stands,
//! only that a first line came, so the lesser bound is the first line's
//! alone. An end refused by its hello is read no further, since its
//! link ends as soon as the hello is weighed; one whose hello is
//! admitted is held to the greater bound from then, through the seconds
//! its link may still wait on a claim before it stands or is turned
//! away.
//!
//! An end that sent a frame past the most would have its link ended
//! there, and again at each link after, since what made the frame is
//! still held. So an end weighs each line it would send too
//! ([`past_most`]) and leaves one past the most unsent, saying so once a
//! link: the link stands, and the rest it carries crosses.
//!
//! The most is of one line as sent. Nothing bounds how many frames wait
//! unread at once, nor how much a frame holds once parsed: both are the
//! link's to bound, and it doesn't yet.

use std::io;

use tokio::io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, BufReader};

use super::{Frame, tally};
use crate::lend::Lend;
use crate::lend::serve::{MOST_BODY, MOST_HEAD};

/// The most bytes a line of a link may be, its ending apart: 64 MiB,
/// over the largest frame an end sends.
///
/// That frame is `Frame::Lend`, a model call asked of a worker's lender,
/// at most 45,133,484 bytes ([`LARGEST_LEND`]) as `lend serve` and the
/// forge ask one; a node asked a larger one by another client refuses
/// it ([`lend_past_most`]). No other frame an end bounds comes near it:
/// a piece of a file carries 64 KiB of it, and 1 MiB from an end built
/// before pieces shrank; what hyphae write is 320 KiB, and the carries
/// told 256 KiB.
///
/// The frames no code bounds say far less than it, as a rule. A
/// message, a steer and a presence are words. A `Have` names each
/// message held, at some forty bytes. A `Replies` says what a talk
/// wrote since the other end last read it, in one line however much.
/// A share's `Holds` said anew names every file of a quest, at about
/// four hundred bytes a file where paths are short and few machines
/// changed each, so it reaches this at about 160,000 such files:
/// sixteen scratch folders each as full as one may be shared. Longer
/// paths, or more machines counted in a file's version, reach it at
/// fewer.
///
/// One of these past the most goes unsent, and said, by an end that
/// weighs what it sends: that quest's files, or that talk, then cross
/// by this link no more until less is held. An end built before lines
/// were weighed sends it, and its link ends there at each try; so
/// does a file of some 48 MiB or more sent whole, as only an end built
/// before files crossed in pieces, on 28 October 2026, sends one.
pub(super) const LINE_MOST: usize = 64 * 1024 * 1024;

/// The most bytes a link's first line, the hello, may be: 64 KiB. A
/// hello is a machine's name, a realm's, a version and a word for each
/// thing its end carries, under a kibibyte in all, and it is read before
/// its end is admitted, so it is held to far less than a frame is.
pub(super) const HELLO_MOST: usize = 64 * 1024;

/// The most bytes a `Frame::Lend` comes to as a line, as `lend serve`
/// and the forge ask one. Its body is a request's, at most
/// [`MOST_BODY`], 32 MiB, said in base64: 44,739,244 bytes. Its method,
/// path and headers come of a request's head, at most [`MOST_HEAD`],
/// 64 KiB, and JSON says no byte of a string in more than six: 393,216.
/// The rest of the frame, its names, its ask and its budget, is given a
/// kibibyte.
const LARGEST_LEND: usize = MOST_BODY.div_ceil(3) * 4 + 6 * MOST_HEAD + 1024;

const _: () = assert!(
    LARGEST_LEND < LINE_MOST,
    "a lend's largest frame must fit a line, or lending ends its own link"
);

/// The most bytes of an overlong line's start that the error ending its
/// reading quotes: enough to say a frame's kind and a share's quest.
const BEGAN_SHOWN: usize = 64;

/// The most of a `Frame::Lend`'s line that isn't its lend: its names
/// and its ask, the longest a number is.
const AROUND_A_LEND: usize = 64;

/// `bytes` as a most is said: in whole mebibytes or kibibytes where it
/// is so many, as the docs say each, and in bytes otherwise.
fn sized(bytes: usize) -> String {
    const KIB: usize = 1024;
    const MIB: usize = 1024 * KIB;
    match bytes {
        0 => "0 bytes".to_owned(),
        _ if bytes.is_multiple_of(MIB) => format!("{} MiB", bytes / MIB),
        _ if bytes.is_multiple_of(KIB) => format!("{} KiB", bytes / KIB),
        _ => format!("{bytes} bytes"),
    }
}

/// What `frame`, which comes to `len` bytes as a line, its ending
/// apart, is called where it is past [`LINE_MOST`] and so goes unsent:
/// its kind, and its quest where it shares something of one. None
/// where it may be sent.
pub(super) fn past_most(frame: &Frame, len: usize) -> Option<String> {
    (len > LINE_MOST).then(|| match frame {
        Frame::Share(say) => match say.quest() {
            Some(quest) => format!("a {} of {quest}", tally::kind(frame)),
            None => format!("a {}", tally::kind(frame)),
        },
        _ => format!("a {}", tally::kind(frame)),
    })
}

/// The line that says `what` ([`past_most`]), of `len` bytes as a line,
/// went unsent.
pub(super) fn unsent(what: &str, len: usize) -> String {
    format!(
        "{what} comes to {len} bytes as a line, past the {} one may be, so it goes unsent \
         on this link, and each like it: the other end would end the link at it",
        sized(LINE_MOST)
    )
}

/// Why `lend` can't be asked over a link, if it can't: as a frame it
/// would pass [`LINE_MOST`] and go unsent, its asker left waiting on
/// an answer that never comes. `lend serve` and the forge ask none so
/// large; a node holds what any other client asks of it to the same.
/// A lend that fits whatever JSON makes of it is judged by its lengths
/// alone, and only a larger one is weighed as it would be said.
#[must_use]
pub fn lend_past_most(lend: &Lend) -> Option<String> {
    let room = LINE_MOST - AROUND_A_LEND;
    let strings = lend.budget.as_ref().map_or(0, String::len)
        + lend.method.len()
        + lend.path.len()
        + lend.body.len()
        + lend
            .headers
            .iter()
            .map(|(name, value)| name.len() + value.len() + AROUND_A_LEND)
            .sum::<usize>();
    // JSON says no byte of a string in more than six.
    if strings.saturating_mul(6).saturating_add(AROUND_A_LEND) <= room {
        return None;
    }
    let mut weighed = Weighed(0);
    // A lend it can't weigh is taken as over, so it is refused.
    let said = serde_json::to_writer(&mut weighed, lend).map_or(usize::MAX, |()| weighed.0);
    (said > room).then(|| {
        format!(
            "a lend comes to more than {} as a link says it, the most one may be: its body \
             is {} bytes in base64, and a request's body is at most {MOST_BODY} bytes",
            sized(LINE_MOST),
            lend.body.len()
        )
    })
}

/// How many bytes were written to it, none of them kept.
struct Weighed(usize);

impl io::Write for Weighed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The lines of one end of a link, none past the most it may be. A
/// call to [`Lines::next_line`] keeps what it has read of a line to
/// itself, so one dropped before it ends loses that much: unlike
/// [`tokio::io::Lines`], this is for a reader that awaits each line to
/// its end, as a link's does in a task of its own, and never for one
/// arm of a `select!`.
pub(super) struct Lines<R> {
    /// What the lines are read from.
    reading: BufReader<R>,
    /// The most bytes the first line may be, until it is read.
    first: Option<usize>,
    /// The most bytes each line after it may be.
    after: usize,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    /// The lines of `reading`, a link's: the first held to [`HELLO_MOST`]
    /// and each after it to [`LINE_MOST`].
    pub(super) fn new(reading: R) -> Self {
        Self::held_to(reading, HELLO_MOST, LINE_MOST)
    }

    /// The lines of `reading`, its first held to `first` bytes and each
    /// after it to `after`.
    fn held_to(reading: R, first: usize, after: usize) -> Self {
        Self {
            reading: BufReader::new(reading),
            first: Some(first),
            after,
        }
    }

    /// The next line, without its ending, or none once the other end has
    /// closed. A line past the most it may be, ended or not, is an error
    /// that says so and how it began, as is one that isn't UTF-8; a
    /// reading ends at either, as a link's does. Not to be dropped
    /// before it answers, which loses what it read of a line.
    pub(super) async fn next_line(&mut self) -> io::Result<Option<String>> {
        let (most, which) = match self.first {
            Some(most) => (most, "its first line"),
            None => (self.after, "a line"),
        };
        // A line of the most bytes and its ending is read whole, and of
        // a longer one no more than shows it to be longer.
        let room = u64::try_from(most.saturating_add("\r\n".len())).unwrap_or(u64::MAX);
        let mut line = Vec::new();
        let read = (&mut self.reading)
            .take(room)
            .read_until(b'\n', &mut line)
            .await?;
        if read == 0 {
            return Ok(None);
        }
        if line.ends_with(b"\n") {
            line.pop();
            if line.ends_with(b"\r") {
                line.pop();
            }
        }
        if line.len() > most {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                past(which, most, &line),
            ));
        }
        self.first = None;
        String::from_utf8(line).map(Some).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "a line off the link isn't UTF-8",
            )
        })
    }
}

/// What a reading says of `line`, past the `most` bytes `which` may be:
/// the bound as the docs say it, and how the line began, since a
/// frame's kind and a share's quest are its first bytes and say what to
/// thin, or which end to update. The start is the other end's words,
/// quoted with each character a line could turn on escaped, and less
/// the return its ending may have begun with.
fn past(which: &str, most: usize, line: &[u8]) -> String {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let began = String::from_utf8_lossy(&line[..line.len().min(BEGAN_SHOWN)]);
    format!(
        "the other end sent {which} of more than {}, the most one may be; it began {began:?}",
        sized(most)
    )
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::Value;
    use tokio::io::{AsyncWriteExt as _, DuplexStream, WriteHalf};
    use tokio::sync::mpsc::UnboundedReceiver;
    use tokio::task::JoinHandle;

    use crate::lend::Lend;
    use crate::lend::serve::{MOST_BODY, MOST_HEAD};
    use crate::link::membership::{Membership as _, Realm};
    use crate::link::tally::Counted;
    use crate::link::{
        Connection, Ending, Frame, Reader, failure_said, never_stood, read_frames, run, send,
    };
    use crate::store::memory::Memory;

    use super::{HELLO_MOST, LARGEST_LEND, LINE_MOST, Lines, sized};

    /// How long a test waits on what should come at once before it fails
    /// rather than hang.
    const GUARD: Duration = Duration::from_secs(30);

    /// The frames read of what an end writes: each of `written` in turn,
    /// and then nothing, its end left open as an end that never ends a
    /// line leaves its own.
    fn read_of(written: Vec<Vec<u8>>) -> (UnboundedReceiver<io::Result<Frame>>, Reader) {
        let (far, near) = tokio::io::duplex(64 * 1024);
        let (_, mut writing) = tokio::io::split(far);
        tokio::spawn(async move {
            for bytes in written {
                if writing.write_all(&bytes).await.is_err() {
                    return;
                }
            }
            std::future::pending::<()>().await;
        });
        read_frames(Box::new(near), Arc::default(), Arc::default())
    }

    /// The next of `frames`, which a test fails without rather than hang.
    async fn next(frames: &mut UnboundedReceiver<io::Result<Frame>>) -> Option<io::Result<Frame>> {
        tokio::time::timeout(GUARD, frames.recv())
            .await
            .expect("the reading says something of what was written")
    }

    /// The hello of a machine in a realm, as a line.
    fn hello() -> Vec<u8> {
        let hello = Realm {
            name: "work".to_owned(),
            machine: "kestrel".to_owned(),
        }
        .hello();
        line(&Frame::Hello(hello))
    }

    /// A hello whose line is `len` bytes, its ending apart: its machine's
    /// name is as long as that takes.
    fn hello_of(len: usize) -> Vec<u8> {
        let named = |machine: String| {
            line(&Frame::Hello(crate::link::membership::Hello {
                machine,
                ..Realm {
                    name: "work".to_owned(),
                    machine: String::new(),
                }
                .hello()
            }))
        };
        let unnamed = named(String::new()).len() - "\n".len();
        named("k".repeat(len - unnamed))
    }

    /// What is read of `written` and then its end, the first line held
    /// to `first` bytes and each after it to `after`: each line, and what
    /// the error that ended the reading said, if one did.
    async fn lines_of(written: &[u8], first: usize, after: usize) -> Vec<Result<String, String>> {
        let mut lines = Lines::held_to(written, first, after);
        let mut read = Vec::new();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => read.push(Ok(line)),
                Ok(None) => return read,
                Err(error) => {
                    read.push(Err(error.to_string()));
                    return read;
                }
            }
        }
    }

    /// What a reading says of a line that began `began` and is past
    /// the `most` that `which` may be.
    fn past(which: &str, most: &str, began: &str) -> String {
        format!(
            "the other end sent {which} of more than {most}, the most one may be; it began \
             {began:?}"
        )
    }

    /// Lines within the most are read as they were before one had a
    /// most, and the most is kept to the byte. These ride in the test of
    /// an endless hello, and under its name, for the red-first gate: a
    /// test of their own would pass on main, where each line was read
    /// whole, or not compile there, where no reading could be held to a
    /// few bytes.
    async fn lines_are_read_as_they_were_and_to_the_byte() {
        let line = |line: &str| -> Result<String, String> { Ok(line.to_owned()) };
        assert_eq!(
            lines_of(b"first\r\nnext\n\nlast", 8, 8).await,
            [line("first"), line("next"), line(""), line("last")],
            "each line's ending goes, and the last needs none"
        );
        assert_eq!(
            lines_of(b"12345678\r\n1234567890123456\n", 8, 16).await,
            [line("12345678"), line("1234567890123456")],
            "a line of the most bytes is read, its ending apart"
        );
        assert_eq!(
            lines_of(b"123456789\nnext\n", 8, 16).await,
            [Err(past("its first line", "8 bytes", "123456789"))],
            "a first line a byte longer ends the reading, ended or not"
        );
        assert_eq!(
            lines_of(b"123456789", 8, 16).await,
            [Err(past("its first line", "8 bytes", "123456789"))]
        );
        assert_eq!(
            lines_of(b"1\n12345678901234567\r\nnext\n", 8, 16).await,
            [
                line("1"),
                Err(past("a line", "16 bytes", "12345678901234567"))
            ],
            "as does a later one a byte longer"
        );
        assert_eq!(
            lines_of(b"{\"S\":\x1b\xff1234\n", 8, 16).await,
            [Err(past(
                "its first line",
                "8 bytes",
                "{\"S\":\u{1b}\u{fffd}123"
            ))],
            "how it began is said with what a line could turn on escaped, of no more \
             than was read to find it longer"
        );
        assert_eq!(
            [sized(0), sized(1023), sized(HELLO_MOST), sized(LINE_MOST)],
            ["0 bytes", "1023 bytes", "64 KiB", "64 MiB"],
            "a most is said as the docs say it"
        );
        assert_eq!(
            lines_of(b"1\n\xff\nnext\n", 8, 16).await,
            [line("1"), Err("a line off the link isn't UTF-8".to_owned())],
            "a line that isn't UTF-8 ends the reading, as it did"
        );
    }

    /// `frame` as the line an end writes of it.
    fn line(frame: &Frame) -> Vec<u8> {
        let mut line = serde_json::to_vec(frame).expect("a frame is said as JSON");
        line.push(b'\n');
        line
    }

    // Our council on the bound of the asks an outbox keeps (F34): a line
    // was read to its end however long, so an end that never ended its
    // first one, before any membership had admitted it, had this one
    // keep all it sent.
    #[tokio::test]
    async fn a_hello_that_never_ends_ends_the_reading() {
        let (mut frames, _reader) = read_of(vec![vec![b'a'; 1024 * 1024]]);
        let ended = next(&mut frames).await;
        assert!(
            matches!(&ended, Some(Err(error)) if error.kind() == io::ErrorKind::InvalidData),
            "a mebibyte of a first line with no end to it ends the reading: {:?}",
            ended.map(|frame| frame.map(|_| "a frame"))
        );
        // What ends it is what its link fails with, so it says which
        // bound and how much.
        assert_eq!(
            ended.and_then(Result::err).map(|error| error.to_string()),
            Some(past("its first line", "64 KiB", &"a".repeat(64)))
        );
        let (mut frames, _reader) = read_of(vec![hello_of(HELLO_MOST)]);
        assert!(
            matches!(next(&mut frames).await, Some(Ok(Frame::Hello(_)))),
            "a hello of the most bytes one may be is read"
        );
        let longer = hello_of(HELLO_MOST + 1);
        let began = String::from_utf8_lossy(&longer[..64]).into_owned();
        let (mut frames, _reader) = read_of(vec![longer]);
        assert_eq!(
            next(&mut frames)
                .await
                .and_then(Result::err)
                .map(|error| error.to_string()),
            Some(past("its first line", "64 KiB", &began)),
            "and one a byte longer ends the reading, though it ends"
        );
        lines_are_read_as_they_were_and_to_the_byte().await;
    }

    // The same finding, of a line after the hello: the longest an end
    // sends is a lend of the largest body one carries, which is read,
    // and one that runs on past any frame ends the reading.
    #[tokio::test]
    async fn a_line_that_never_ends_ends_the_reading_past_the_largest_frame() {
        let largest = Frame::Lend {
            ask: u64::MAX,
            lend: Lend {
                budget: None,
                method: "POST".to_owned(),
                path: "/apis/anthropic/v1/messages".to_owned(),
                headers: vec![("x".to_owned(), "\u{1}".repeat(MOST_HEAD))],
                body: "A".repeat(MOST_BODY.div_ceil(3) * 4),
            },
        };
        // The figure the docs give is what a lend at its limits comes to
        // as a line, and no less.
        let said = line(&largest);
        assert!(
            said.len() - "\n".len() <= LARGEST_LEND,
            "the largest lend comes to {} bytes as a line, past the {LARGEST_LEND} worked out",
            said.len() - "\n".len()
        );
        let endless = vec![b'a'; LINE_MOST + "\r\n".len()];
        let (mut frames, _reader) = read_of(vec![hello(), said, endless]);
        assert!(
            matches!(next(&mut frames).await, Some(Ok(Frame::Hello(_)))),
            "its hello is read"
        );
        // Matched rather than compared, which would print the body.
        assert!(
            matches!(next(&mut frames).await, Some(Ok(read)) if read == largest),
            "the largest lend an end sends is read whole"
        );
        let ended = next(&mut frames).await;
        assert!(
            matches!(&ended, Some(Err(error)) if error.kind() == io::ErrorKind::InvalidData),
            "a line longer than any frame with no end to it ends the reading: {:?}",
            ended.map(|frame| frame.map(|_| "a frame"))
        );
        assert_eq!(
            ended.and_then(Result::err).map(|error| error.to_string()),
            Some(past("a line", "64 MiB", &"a".repeat(64)))
        );
    }

    /// A message whose line is `len` bytes, its ending apart.
    fn message_of(len: usize) -> Frame {
        let said = |body: String| Frame::Message {
            id: "m".to_owned(),
            body: Value::String(body),
        };
        let around = line(&said(String::new())).len() - "\n".len();
        said("a".repeat(len - around))
    }

    // Our council on the most a line may be (F22): only the reading
    // weighed a line, so an end sent one past the most at each link, and
    // each link ended there, where before the line was read and the link
    // stood.
    #[tokio::test]
    async fn a_frame_past_the_most_a_line_may_be_goes_unsent() {
        let mut writing = Counted::new(Vec::new(), 0);
        let longer = message_of(LINE_MOST + 1);
        for _ in 0..2 {
            send(&mut writing, &longer)
                .await
                .expect("a frame left unsent fails no link");
        }
        drop(longer);
        assert!(
            writing.writing.is_empty(),
            "a frame a byte past the most a line may be isn't written, and {} bytes were",
            writing.writing.len()
        );
        assert_eq!(writing.tally.whole().frames, 0, "nor is it counted as sent");
        let unsent: Vec<String> = crate::lines::said()
            .into_iter()
            .filter(|said| said.contains("goes unsent"))
            .collect();
        assert!(
            matches!(&unsent[..], [said] if said.starts_with("a Message comes to 67108865 bytes")
                && said.contains("past the 64 MiB one may be")),
            "that it went unsent is said once a link, naming its kind: {unsent:?}"
        );
        let most = message_of(LINE_MOST);
        send(&mut writing, &most).await.expect("a frame is written");
        // Matched rather than compared, which would print the line.
        assert!(
            writing.writing == line(&most),
            "one of the most bytes a line may be is written whole"
        );
    }

    /// Skiff's end of a link run over a pipe, and the far end's way to
    /// write to it; what skiff writes is read and let go, so its end
    /// never waits on a pipe nobody empties. Its link waits on a hello
    /// as long as one takes, so only what is written ends it.
    fn skiff_linked() -> (JoinHandle<io::Result<Ending>>, WriteHalf<DuplexStream>) {
        let (near, far) = tokio::io::duplex(64 * 1024);
        let (reading, writing) = tokio::io::split(near);
        let (mut far_reading, far_writing) = tokio::io::split(far);
        tokio::spawn(async move {
            let _ = tokio::io::copy(&mut far_reading, &mut tokio::io::sink()).await;
        });
        let connection = Connection {
            reading: Box::new(reading),
            writing: Box::new(writing),
            keep: Box::new(()),
            said: None,
            releases: false,
            worker: false,
            hello_within: None,
            named: None,
            way: None,
        };
        let skiff = Realm {
            name: "work".to_owned(),
            machine: "skiff".to_owned(),
        };
        let link =
            tokio::spawn(
                async move { run(Memory::default(), &skiff, connection, None, None).await },
            );
        (link, far_writing)
    }

    /// How a link ended that a test fails without rather than hang:
    /// the error it failed with.
    async fn failed(link: JoinHandle<io::Result<Ending>>) -> io::Error {
        tokio::time::timeout(GUARD, link)
            .await
            .expect("a line past the most it may be ends its link")
            .expect("the link's end runs to its end")
            .expect_err("a link ended by a line past its most fails")
    }

    // Our council on the most a line may be (F28): the reading ended in
    // an error, and nothing showed a link ending on it in words a person
    // reads, nor what the node, which asks whether a link ever stood,
    // was told of it.
    #[tokio::test]
    async fn a_link_ends_on_a_line_past_its_most_saying_which_and_how_it_began() {
        let (link, mut far) = skiff_linked();
        far.write_all(&vec![b'a'; HELLO_MOST + "\r\n".len()])
            .await
            .expect("the far end writes a first line with no end");
        let error = failed(link).await;
        assert_eq!(
            failure_said(&error),
            past("its first line", "64 KiB", &"a".repeat(64))
        );
        assert!(
            never_stood(&error),
            "a link ended by its first line never stood, as one whose hello is refused"
        );

        let (link, mut far) = skiff_linked();
        let mut written = hello();
        written.extend(line(&message_of(LINE_MOST + 1)));
        let began = String::from_utf8_lossy(&written[hello().len()..][..64]).into_owned();
        tokio::spawn(async move {
            // Its link ends before all of it is taken.
            let _ = far.write_all(&written).await;
            std::future::pending::<()>().await;
        });
        let error = failed(link).await;
        assert_eq!(failure_said(&error), past("a line", "64 MiB", &began));
        assert!(
            !never_stood(&error),
            "a link ended by a later line stood first"
        );
    }
}
