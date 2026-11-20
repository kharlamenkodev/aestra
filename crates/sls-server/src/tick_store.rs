//! Job-owned append-only tick storage: one JSON Lines frame per scenario tick.

use crate::Failure;
use crate::workload::{FrameContract, TickFrames};
use serde_json::Value;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Append-only, line-delimited storage for one admitted scenario's tick frames.
pub(crate) struct TickStore<'a> {
    path: &'a Path,
}

impl<'a> TickStore<'a> {
    /// Bind the store path without touching the filesystem.
    pub(crate) fn new(path: &'a Path) -> Self {
        Self { path }
    }

    /// Open one append session; the owned handle is closed on drop.
    pub(crate) fn appender(&self) -> Result<TickAppender, Failure> {
        Ok(TickAppender::new(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.path)?,
        ))
    }

    /// Publish a completed pending store by atomic rename, synchronizing the parent directory.
    pub(crate) fn publish(&self, pending: &Path) -> Result<(), Failure> {
        std::fs::rename(pending, self.path)?;
        sync_parent(self.path)
    }

    /// Remove the store, tolerating absence, synchronizing the parent directory.
    pub(crate) fn discard(&self) -> Result<(), Failure> {
        match std::fs::remove_file(self.path) {
            Ok(()) => sync_parent(self.path),
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(cause) => Err(cause.into()),
        }
    }

    /// Open a streaming reader yielding one parsed tick frame at a time.
    pub(crate) fn reader(&self) -> Result<impl Iterator<Item = Result<Value, Failure>>, Failure> {
        Ok(TickLines::new(BufReader::new(std::fs::File::open(
            self.path,
        )?)))
    }
}

impl TickFrames for TickStore<'_> {
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure> {
        Ok(Box::new(self.reader()?))
    }
    fn frame_failure(&self, cause: Failure) -> crate::workload::EvaluationFailure {
        crate::workload::EvaluationFailure::TickStore(cause)
    }
}

/// Synchronize the owning directory so create/rename/removal of the store is durable.
fn sync_parent(path: &Path) -> Result<(), Failure> {
    std::fs::File::open(
        path.parent()
            .ok_or("store destination needs a parent directory")?,
    )?
    .sync_all()?;
    Ok(())
}

/// One buffered append session over a tick store; the owned handle closes on drop.
pub(crate) struct TickAppender {
    file: BufWriter<std::fs::File>,
}

impl TickAppender {
    fn new(file: std::fs::File) -> Self {
        Self {
            file: BufWriter::new(file),
        }
    }

    /// Append one tick frame as a single JSON line.
    pub(crate) fn append(&mut self, tick: &Value) -> Result<(), Failure> {
        serde_json::to_writer(&mut self.file, tick)?;
        self.file.write_all(b"\n")?;
        Ok(())
    }

    /// Flush buffered frames and synchronize them with the storage device.
    pub(crate) fn sync(&mut self) -> Result<(), Failure> {
        self.file.flush()?;
        self.file.get_ref().sync_all()?;
        Ok(())
    }
}

/// The classified outcome of rejecting a tick stream.
#[derive(Debug)]
pub(crate) enum TickRejection {
    /// The client body was truncated, malformed or inconsistent: reject with 422.
    Invalid(Failure),
    /// The job-owned store could not be written or synchronized: reject with 500.
    Storage(Failure),
}

/// Streaming admission of one scenario's tick frames into a pending store.
pub(crate) struct StreamedTicks {
    pending: PathBuf,
    contract: FrameContract,
    declared: u64,
}

impl StreamedTicks {
    /// Bind the pending destination, the frame contract and the declared tick count.
    pub(crate) fn new(pending: PathBuf, contract: FrameContract, declared: u64) -> Self {
        Self {
            pending,
            contract,
            declared,
        }
    }

    /// Stream frames line-by-line into the pending store; a rejection discards it.
    pub(crate) fn accept(&self, reader: &mut dyn BufRead) -> Result<u64, TickRejection> {
        let store = TickStore::new(&self.pending);
        let mut appender = store.appender().map_err(TickRejection::Storage)?;
        let mut count: u64 = 0;
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Err(cause) => {
                    return Err(self.reject(&store, TickRejection::Invalid(cause.into())));
                }
                Ok(0) => break,
                Ok(_) => {}
            }
            if line.trim().is_empty() {
                continue;
            }
            let parsed = serde_json::from_str::<Value>(line.trim_end())
                .map_err(|cause| self.reject(&store, TickRejection::Invalid(cause.into())))?;
            let frame = self
                .contract
                .frame(parsed)
                .map_err(|cause| self.reject(&store, TickRejection::Invalid(cause)))?;
            appender
                .append(&frame)
                .map_err(|cause| self.reject(&store, TickRejection::Storage(cause)))?;
            count += 1;
        }
        if count != self.declared {
            return Err(self.reject(
                &store,
                TickRejection::Invalid(
                    format!(
                        "streamed {} ticks differ from the declared {}",
                        count, self.declared
                    )
                    .into(),
                ),
            ));
        }
        appender
            .sync()
            .map_err(|cause| self.reject(&store, TickRejection::Storage(cause)))?;
        Ok(count)
    }

    fn reject(&self, store: &TickStore<'_>, rejection: TickRejection) -> TickRejection {
        let _ = store.discard();
        rejection
    }
}

struct TickLines {
    reader: BufReader<std::fs::File>,
}

impl TickLines {
    fn new(reader: BufReader<std::fs::File>) -> Self {
        Self { reader }
    }
}

impl Iterator for TickLines {
    type Item = Result<Value, Failure>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Err(cause) => return Some(Err(cause.into())),
            Ok(0) => return None,
            Ok(_) => {}
        }
        Some(serde_json::from_str(line.trim_end()).map_err(|cause| -> Failure { Box::new(cause) }))
    }
}

#[cfg(test)]
mod tests;
