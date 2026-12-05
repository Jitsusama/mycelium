//! What a link reads of a line the other end never ends.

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

    /// The most bytes a link's first line may be, its ending apart.
    const HELLO_MOST: usize = 64 * 1024;

    /// The most bytes each line after it may be, its ending apart.
    const LINE_MOST: usize = 64 * 1024 * 1024;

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

    /// What a reading says of a line that began `began` and is past
    /// the `most` that `which` may be.
    fn past(which: &str, most: &str, began: &str) -> String {
        format!(
            "the other end sent {which} of more than {most}, the most one may be; it began \
             {began:?}"
        )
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
        let said = line(&largest);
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
