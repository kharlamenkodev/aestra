//! The result-writing seam: one job result written to the server's filesystem.
//!
//! CSV is the only format today; the trait exists so other formats can plug in
//! without changing the evaluation (ADR 0002).

use crate::Failure;
use crate::export::{Column, Csv, CsvEncoding};
use serde_json::Value;
use std::io::{BufWriter, Write};
use std::path::Path;

/// One session writing one result one row at a time; the owned file closes on drop.
///
/// `#[allow(dead_code)]` is temporary: ticket 05 wires the writer into the
/// evaluation, which is the first production consumer (precedent: `MemoryTicks`
/// in ticket 02).
#[allow(dead_code)]
pub(crate) trait ResultSession {
    /// Append one flattened row as a single RFC 4180 record.
    fn row(&mut self, values: &[Value]) -> Result<(), Failure>;
    /// Flush buffered rows and synchronize them with the storage device.
    fn finish(&mut self) -> Result<(), Failure>;
}

/// Writes one job result to the server's filesystem, durably.
///
/// The seam behind which concrete formats live: the evaluation feeds the same
/// metadata, columns, and rows regardless of format, so a new format needs no
/// evaluation change.
#[allow(dead_code)]
pub(crate) trait ResultWriter {
    /// Open one result at `path`, writing the metadata section and unit-bearing header.
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure>;
}

/// The self-describing CSV result: metadata section, unit-bearing header, one row per tick.
#[allow(dead_code)]
pub(crate) struct CsvResultWriter;

impl ResultWriter for CsvResultWriter {
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure> {
        let file = std::fs::File::create(path)?;
        let mut output = BufWriter::new(file);
        output.write_all(&Metadata::new("provenance", provenance).line()?)?;
        output.write_all(&Metadata::new("configuration", configuration).line()?)?;
        let csv = Csv::new(columns.to_vec());
        output.write_all(&CsvEncoding::header(&csv))?;
        DirectorySync::new(path).sync()?;
        Ok(Box::new(CsvSession { output, csv }))
    }
}

/// One `# key: <compact JSON>\r\n` metadata line of the self-describing header.
struct Metadata<'a> {
    key: &'a str,
    value: &'a Value,
}
impl<'a> Metadata<'a> {
    fn new(key: &'a str, value: &'a Value) -> Self {
        Self { key, value }
    }
    /// The single-line metadata record, compact JSON with no embedded newlines.
    fn line(&self) -> Result<Vec<u8>, Failure> {
        let mut line = format!("# {}: ", self.key).into_bytes();
        serde_json::to_writer(&mut line, self.value)?;
        line.extend_from_slice(b"\r\n");
        Ok(line)
    }
}

struct CsvSession {
    output: BufWriter<std::fs::File>,
    csv: Csv,
}

impl ResultSession for CsvSession {
    fn row(&mut self, values: &[Value]) -> Result<(), Failure> {
        self.output
            .write_all(&CsvEncoding::record(&self.csv, values)?)?;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), Failure> {
        self.output.flush()?;
        self.output.get_ref().sync_all()?;
        Ok(())
    }
}

/// Synchronization of the owning directory, so creation of the result is durable.
struct DirectorySync<'a> {
    path: &'a Path,
}
impl<'a> DirectorySync<'a> {
    fn new(path: &'a Path) -> Self {
        Self { path }
    }
    /// Open the parent directory and synchronize it with the storage device.
    fn sync(&self) -> Result<(), Failure> {
        std::fs::File::open(
            self.path
                .parent()
                .ok_or("result destination needs a parent directory")?,
        )?
        .sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
