//! The mechanical readiness relay: a `Write` adapter that forwards every
//! byte and flush to the wrapped writer unchanged, frames the one complete
//! flushed announcement record, and notifies a listener only after that
//! record is complete. Launch reactions live with the listener's owner,
//! never inside `write`/`flush`, so the server's receive loop is never
//! blocked by desktop work.

use std::io::{self, Write};

/// The notification boundary reached once a complete announcement is flushed.
pub(crate) trait Announce {
    /// Observe one complete announcement record, without its trailing newline.
    fn announced(&self, record: &str);
}

/// A readiness writer decorating the real output stream with the framing of
/// one complete flushed announcement.
pub(crate) struct ReadinessRelay<Inner, Listener> {
    inner: Inner,
    listener: Listener,
    pending: Vec<u8>,
}

impl<Inner, Listener> ReadinessRelay<Inner, Listener> {
    /// Bind the forwarded writer and the announcement listener without
    /// writing anything.
    pub(crate) fn new(inner: Inner, listener: Listener) -> Self {
        Self {
            inner,
            listener,
            pending: Vec::new(),
        }
    }
}

impl<Inner, Listener> Write for ReadinessRelay<Inner, Listener>
where
    Inner: Write,
    Listener: Announce,
{
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buffer)?;
        self.pending.extend_from_slice(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()?;
        if self.pending.ends_with(b"\n") {
            let record = String::from_utf8_lossy(&self.pending[..self.pending.len() - 1]);
            self.listener.announced(&record);
            self.pending.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Announce, ReadinessRelay};
    use std::cell::RefCell;
    use std::io::{self, Write};
    use std::rc::Rc;

    struct RecordingAnnounce {
        records: Rc<RefCell<Vec<String>>>,
    }

    impl Announce for RecordingAnnounce {
        fn announced(&self, record: &str) {
            self.records.borrow_mut().push(record.to_owned());
        }
    }

    /// The test-owned shared recorder: the relay holds one clone, the test
    /// reads the other, so no production getter is needed for observation.
    #[derive(Clone, Default)]
    struct SharedSink {
        bytes: Rc<RefCell<Vec<u8>>>,
        flushes: Rc<RefCell<usize>>,
    }

    impl Write for SharedSink {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.bytes.borrow_mut().extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            *self.flushes.borrow_mut() += 1;
            Ok(())
        }
    }

    struct BrokenWriter;

    impl Write for BrokenWriter {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "write refused"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct RefusedFlush;

    impl Write for RefusedFlush {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "flush refused"))
        }
    }

    struct Silent;

    impl Announce for Silent {
        fn announced(&self, _record: &str) {}
    }

    #[test]
    fn forwards_every_byte_and_flush_unchanged() {
        let sink = SharedSink::default();
        let mut relay = ReadinessRelay::new(sink.clone(), Silent);
        relay
            .write_all(b"{\"server_id\":\"7f3d\"")
            .expect("forward the first fragment");
        relay.flush().expect("forward the first flush");
        relay
            .write_all(b",\"port\":41873}\n")
            .expect("forward the second fragment");
        relay.flush().expect("forward the second flush");
        assert_eq!(
            sink.bytes.borrow().as_slice(),
            b"{\"server_id\":\"7f3d\",\"port\":41873}\n",
            "the wrapped writer must receive every announced byte unchanged",
        );
    }

    #[test]
    fn forwards_every_flush_unchanged() {
        let sink = SharedSink::default();
        let mut relay = ReadinessRelay::new(sink.clone(), Silent);
        relay.flush().expect("forward an empty flush");
        relay.write_all(b"record\n").expect("forward a record");
        relay.flush().expect("forward the record flush");
        assert_eq!(
            *sink.flushes.borrow(),
            2,
            "every flush must reach the wrapped writer, announced record or not",
        );
    }

    #[test]
    fn announces_only_the_complete_flushed_record() {
        let sink = SharedSink::default();
        let records = Rc::new(RefCell::new(Vec::new()));
        let mut relay = ReadinessRelay::new(
            sink,
            RecordingAnnounce {
                records: Rc::clone(&records),
            },
        );
        relay
            .write_all(b"{\"server_id\":\"7f3d\"")
            .expect("forward a partial record");
        relay.flush().expect("flush the partial record");
        relay
            .write_all(b",\"port\":41873}\n")
            .expect("forward the completing fragment");
        relay.flush().expect("flush the complete record");
        assert_eq!(
            records.borrow().as_slice(),
            ["{\"server_id\":\"7f3d\",\"port\":41873}"],
            "an incomplete record must never be announced; the complete flushed one must be",
        );
    }

    #[test]
    fn propagates_a_write_failure_of_the_wrapped_stream() {
        let mut relay = ReadinessRelay::new(BrokenWriter, Silent);
        assert_eq!(
            relay.write(b"record").map_err(|error| error.kind()),
            Err(io::ErrorKind::BrokenPipe),
            "a wrapped-stream write failure must surface, never become a fabricated success",
        );
    }

    #[test]
    fn propagates_a_flush_failure_of_the_wrapped_stream() {
        let mut relay = ReadinessRelay::new(RefusedFlush, Silent);
        relay.write_all(b"record\n").expect("forward the record");
        assert_eq!(
            relay.flush().map_err(|error| error.kind()),
            Err(io::ErrorKind::BrokenPipe),
            "a wrapped-stream flush failure must surface instead of announcing readiness",
        );
    }
}
