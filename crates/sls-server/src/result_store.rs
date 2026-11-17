//! Job-owned append-only result storage: one JSON Lines row per evaluated tick.

use crate::Failure;
use serde_json::Value;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

/// Append-only, line-delimited storage for one timeline job's result rows.
pub(crate) struct ResultStore<'a> {
    path: &'a Path,
}

impl<'a> ResultStore<'a> {
    /// Bind the store path without touching the filesystem.
    pub(crate) fn new(path: &'a Path) -> Self {
        Self { path }
    }

    /// Open one append session; the owned handle is closed on drop. Creating the store
    /// synchronizes the parent directory so the new job-owned file is durable.
    pub(crate) fn appender(&self) -> Result<RowAppender, Failure> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path)?;
        sync_parent(self.path)?;
        Ok(RowAppender::new(file))
    }

    /// Remove the store, tolerating absence, synchronizing the parent directory.
    pub(crate) fn discard(&self) -> Result<(), Failure> {
        match std::fs::remove_file(self.path) {
            Ok(()) => sync_parent(self.path),
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(cause) => Err(cause.into()),
        }
    }

    /// Open a streaming read pass yielding one parsed result row at a time.
    pub(crate) fn reader(&self) -> Result<ResultRows, Failure> {
        ResultRows::open(self.path)
    }
}

/// Synchronize the owning directory so removal of the store is durable.
fn sync_parent(path: &Path) -> Result<(), Failure> {
    std::fs::File::open(
        path.parent()
            .ok_or("store destination needs a parent directory")?,
    )?
    .sync_all()?;
    Ok(())
}

/// One buffered append session over a result store; the owned handle closes on drop.
pub(crate) struct RowAppender {
    file: BufWriter<std::fs::File>,
}

impl RowAppender {
    fn new(file: std::fs::File) -> Self {
        Self {
            file: BufWriter::new(file),
        }
    }

    /// Append one result row as a single JSON line.
    pub(crate) fn append(&mut self, row: &Value) -> Result<(), Failure> {
        serde_json::to_writer(&mut self.file, row)?;
        self.file.write_all(b"\n")?;
        Ok(())
    }

    /// Flush buffered rows and synchronize them with the storage device.
    pub(crate) fn sync(&mut self) -> Result<(), Failure> {
        self.file.flush()?;
        self.file.get_ref().sync_all()?;
        Ok(())
    }
}

/// One streaming read pass over a result store; the owned handle closes on drop.
pub(crate) struct ResultRows {
    reader: Option<BufReader<std::fs::File>>,
}

impl ResultRows {
    /// Open the store file for reading without parsing it.
    pub(crate) fn open(path: &Path) -> Result<Self, Failure> {
        Ok(Self {
            reader: Some(BufReader::new(std::fs::File::open(path)?)),
        })
    }
}

impl Iterator for ResultRows {
    type Item = Result<Value, Failure>;

    fn next(&mut self) -> Option<Self::Item> {
        let reader = self.reader.as_mut()?;
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Err(cause) => {
                self.reader = None;
                Some(Err(cause.into()))
            }
            Ok(0) => {
                self.reader = None;
                None
            }
            Ok(_) => Some(
                serde_json::from_str(line.trim_end())
                    .map_err(|cause| -> Failure { Box::new(cause) }),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
