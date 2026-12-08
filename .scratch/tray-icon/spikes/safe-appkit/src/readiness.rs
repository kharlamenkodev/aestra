//! Demonstration in isolation of the readiness handoff proposed for the
//! production CLI: a mechanical `Write` adapter that forwards every byte and
//! flush to the wrapped writer, frames the one complete flushed readiness
//! record, and notifies a listener only after that record is complete. The
//! launch reaction (desktop detection, lease, companion spawn) belongs to
//! the listener's owner, never to `write`/`flush`, so the server's startup
//! receive loop is never blocked by desktop work.

use std::io::{self, Write};

pub trait Announce {
    fn announced(&self, record: &str);
}

pub struct ReadinessRelay<Inner, Listener> {
    inner: Inner,
    listener: Listener,
    pending: Vec<u8>,
}

impl<Inner, Listener> ReadinessRelay<Inner, Listener> {
    pub fn new(inner: Inner, listener: Listener) -> Self {
        Self {
            inner,
            listener,
            pending: Vec::new(),
        }
    }

    pub fn into_inner(self) -> Inner {
        self.inner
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
    use std::cell::RefCell;
    use std::io::{self, Write};

    use super::{Announce, ReadinessRelay};

    struct RecordingAnnounce<'a> {
        records: &'a RefCell<Vec<String>>,
    }

    impl Announce for RecordingAnnounce<'_> {
        fn announced(&self, record: &str) {
            self.records.borrow_mut().push(record.to_owned());
        }
    }

    struct RecordingWriter {
        bytes: Vec<u8>,
        flushes: usize,
    }

    impl RecordingWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                flushes: 0,
            }
        }
    }

    impl Write for RecordingWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            Ok(())
        }
    }

    #[test]
    fn forwards_bytes_and_announces_only_the_complete_flushed_record() {
        let records = RefCell::new(Vec::new());
        let listener = RecordingAnnounce { records: &records };
        let mut relay = ReadinessRelay::new(RecordingWriter::new(), listener);
        relay
            .write_all(b"{\"server_id\":\"7f3d\"")
            .expect("partial write");
        relay.flush().expect("partial flush");
        assert!(
            records.borrow().is_empty(),
            "an incomplete record must not be announced"
        );
        relay.write_all(b",\"port\":41873}\n").expect("final write");
        relay.flush().expect("final flush");
        let inner = relay.into_inner();
        assert_eq!(
            (inner.bytes, inner.flushes, records.into_inner()),
            (
                b"{\"server_id\":\"7f3d\",\"port\":41873}\n".to_vec(),
                2,
                vec!["{\"server_id\":\"7f3d\",\"port\":41873}".to_owned()],
            ),
            "every byte and every flush must be forwarded unchanged and exactly one complete record announced"
        );
    }
}
