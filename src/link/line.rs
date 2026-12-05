//! What a link reads of a line the other end never ends.

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::io::AsyncWriteExt as _;
    use tokio::sync::mpsc::UnboundedReceiver;

    use crate::lend::Lend;
    use crate::lend::serve::{MOST_BODY, MOST_HEAD};
    use crate::link::membership::{Membership as _, Realm};
    use crate::link::{Frame, Reader, read_frames};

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
        let endless = vec![b'a'; 64 * 1024 * 1024 + 2];
        let (mut frames, _reader) = read_of(vec![hello(), line(&largest), endless]);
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
    }
}
