//! The result-writing seam: one job result written to the server's filesystem.
//!
//! CSV is the only format today; the trait exists so other formats can plug in
//! without changing the evaluation (ADR 0002).

use crate::Failure;
use serde::Serialize;
use serde_json::Value;
use std::io::{BufWriter, Write};
use std::path::Path;

/// One session writing one result one row at a time; the owned file closes on drop.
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
pub(crate) trait ResultWriter: Send + Sync {
    /// Open one result at `path`, writing the metadata section and unit-bearing header.
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure>;
}

/// The self-describing CSV result: metadata section, unit-bearing header, one row per observation.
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

/// Remove a partial or superseded result, tolerating absence, syncing the parent directory.
pub(crate) fn discard(path: &Path) -> Result<(), Failure> {
    match std::fs::remove_file(path) {
        Ok(()) => sync_parent(path),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(cause.into()),
    }
}

/// The parsed shape of one CSV result, for validation and out-of-band consumers.
pub(crate) struct CsvResult {
    pub(crate) provenance: Value,
    pub(crate) configuration: Value,
    /// The unit-bearing column names, in order (RFC 4180 unquoted).
    pub(crate) header: Vec<String>,
    /// One row per observation, each cell an unquoted string.
    pub(crate) rows: Vec<Vec<String>>,
}

/// Read one CSV result back: metadata section, header, then one record per row.
///
/// This is the single read path mirroring the writer exactly: leading
/// `# key: <json>` lines become the two metadata values, the first non-`#`
/// line is the header, and every remaining record is one row. Record framing
/// is quote-aware: a CRLF inside a quoted field (a textual identity carrying
/// an embedded line ending) never splits the record, and doubled quotes are
/// consumed by the field decoder, exactly as the writer produced them.
pub(crate) fn read(path: &Path) -> Result<CsvResult, Failure> {
    let text = std::fs::read_to_string(path)?;
    let mut provenance = None;
    let mut configuration = None;
    let mut header = None;
    let mut rows = Vec::new();
    for record in Framing::new(&text).records()? {
        if record.is_empty() {
            continue;
        }
        if header.is_none() && record.starts_with("# ") {
            let entry = record[2..]
                .split_once(": ")
                .ok_or("result metadata line lacks its key separator")?;
            let value = serde_json::from_str(entry.1)?;
            match entry.0 {
                "provenance" => provenance = Some(value),
                "configuration" => configuration = Some(value),
                other => return Err(format!("unknown result metadata key: {other}").into()),
            }
            continue;
        }
        let record = CsvRecord::new(&record).fields()?;
        if header.is_none() {
            header = Some(record);
        } else {
            rows.push(record);
        }
    }
    Ok(CsvResult {
        provenance: provenance.ok_or("result provenance metadata missing")?,
        configuration: configuration.ok_or("result configuration metadata missing")?,
        header: header.ok_or("result header missing")?,
        rows,
    })
}

/// Quote-aware RFC 4180 record framing over the whole result text: records
/// end at CRLF outside quoted fields, so quoted delimiters and embedded line
/// endings stay inside their record.
struct Framing<'a> {
    text: &'a str,
}
impl<'a> Framing<'a> {
    /// Bind the complete result text without scanning it.
    fn new(text: &'a str) -> Self {
        Self { text }
    }
    /// The framed records with their CRLF terminators removed.
    fn records(&self) -> Result<Vec<String>, Failure> {
        let mut framed = Vec::new();
        let mut record = String::new();
        let mut characters = self.text.chars().peekable();
        let mut quoted = false;
        while let Some(character) = characters.next() {
            match character {
                '"' if quoted && characters.peek() == Some(&'"') => {
                    characters.next();
                    record.push('"');
                    record.push('"');
                }
                '"' => {
                    quoted = !quoted;
                    record.push('"');
                }
                '\r' if characters.peek() == Some(&'\n') && !quoted => {
                    characters.next();
                    framed.push(std::mem::take(&mut record));
                }
                _ => record.push(character),
            }
        }
        if quoted {
            return Err("unterminated quoted CSV record".into());
        }
        if !record.is_empty() {
            framed.push(record);
        }
        Ok(framed)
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

/// A manifest column representation.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ColumnKind {
    /// A finite binary64 cell rendered with round-trip precision.
    Number,
    /// A textual cell rendered with RFC 4180 quoting.
    String,
}

/// A named export column with its physical unit and cell kind.
#[derive(Clone, Serialize)]
pub(crate) struct Column {
    pub(crate) key: String,
    pub(crate) unit: String,
    pub(crate) kind: ColumnKind,
}
impl Column {
    pub(crate) fn number(key: impl Into<String>, unit: &str) -> Self {
        Self {
            key: key.into(),
            unit: unit.to_owned(),
            kind: ColumnKind::Number,
        }
    }
    pub(crate) fn string(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            unit: String::new(),
            kind: ColumnKind::String,
        }
    }
    /// The unit-bearing header cell: `key [unit]`, or the bare key when the
    /// column carries no unit. The writer and every read-back validation of
    /// the header share this rendering.
    pub(crate) fn label(&self) -> String {
        if self.unit.is_empty() {
            self.key.clone()
        } else {
            format!("{} [{}]", self.key, self.unit)
        }
    }
}

/// RFC 4180 encoding over one canonical flattened table.
pub(crate) struct Csv {
    columns: Vec<Column>,
}
impl Csv {
    pub(crate) fn new(columns: Vec<Column>) -> Self {
        Self { columns }
    }
    fn header(&self) -> Vec<u8> {
        let mut encoded = String::new();
        for (index, column) in self.columns.iter().enumerate() {
            if index > 0 {
                encoded.push(',');
            }
            encoded.push_str(&column.label());
        }
        encoded.push_str("\r\n");
        encoded.into_bytes()
    }
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure> {
        if values.len() != self.columns.len() {
            return Err("CSV row width differs from its columns".into());
        }
        let mut encoded = String::new();
        for (index, (column, value)) in self.columns.iter().zip(values).enumerate() {
            if index > 0 {
                encoded.push(',');
            }
            let field = match column.kind {
                ColumnKind::Number => Reading::new(value, &column.key).number_text()?,
                ColumnKind::String => Reading::new(value, &column.key).string_text()?.to_owned(),
            };
            let quoted = field.contains([',', '"', '\r', '\n']);
            if quoted {
                encoded.push('"');
                for character in field.chars() {
                    if character == '"' {
                        encoded.push('"');
                    }
                    encoded.push(character);
                }
                encoded.push('"');
            } else {
                encoded.push_str(&field);
            }
        }
        encoded.push_str("\r\n");
        Ok(encoded.into_bytes())
    }
}

/// Encodes one canonical table as RFC 4180 CSV, incrementally or buffered.
pub(crate) trait CsvEncoding {
    /// The RFC 4180 `key [unit]` header record with its CRLF terminator.
    fn header(&self) -> Vec<u8>;
    /// One RFC 4180 record for a row aligned with these columns, with its CRLF terminator.
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure>;
}
impl CsvEncoding for Csv {
    fn header(&self) -> Vec<u8> {
        self.header()
    }
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure> {
        self.record(values)
    }
}

/// One typed cell of one flattened row, read against its column contract.
pub(crate) struct Reading<'a> {
    value: &'a Value,
    name: &'a str,
}
impl<'a> Reading<'a> {
    pub(crate) fn new(value: &'a Value, name: &'a str) -> Self {
        Self { value, name }
    }
    pub(crate) fn number(&self) -> Result<Value, Failure> {
        if self.value.is_number() {
            Ok(self.value.clone())
        } else {
            Err(format!("flattened {} is not a number", self.name).into())
        }
    }
    pub(crate) fn number_text(&self) -> Result<String, Failure> {
        self.value
            .as_f64()
            .map(|value| value.to_string())
            .ok_or_else(|| format!("flattened {} is not a number", self.name).into())
    }
    pub(crate) fn string(&self) -> Result<Value, Failure> {
        if self.value.is_string() {
            Ok(self.value.clone())
        } else {
            Err(format!("flattened {} is not text", self.name).into())
        }
    }
    pub(crate) fn string_text(&self) -> Result<&'a str, Failure> {
        self.value
            .as_str()
            .ok_or_else(|| format!("flattened {} is not text", self.name).into())
    }
    pub(crate) fn vector(&self) -> Result<&'a [Value], Failure> {
        self.value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| format!("flattened {} is not an array", self.name).into())
    }
}

/// One physical line of a read-back CSV result, decoded into its fields.
struct CsvRecord<'a> {
    line: &'a str,
}
impl<'a> CsvRecord<'a> {
    fn new(line: &'a str) -> Self {
        Self { line }
    }
    /// The RFC 4180 fields of this line, unquoted, per the writer's quoting rules.
    fn fields(&self) -> Result<Vec<String>, Failure> {
        let mut fields = Vec::new();
        let mut field = String::new();
        let mut characters = self.line.chars().peekable();
        while let Some(character) = characters.next() {
            if character == '"' {
                loop {
                    match characters.next() {
                        Some('"') if characters.peek() == Some(&'"') => {
                            characters.next();
                            field.push('"');
                        }
                        Some('"') => break,
                        Some(other) => field.push(other),
                        None => return Err("unterminated quoted CSV field".into()),
                    }
                }
            } else if character == ',' {
                fields.push(std::mem::take(&mut field));
            } else {
                field.push(character);
            }
        }
        fields.push(field);
        Ok(fields)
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

/// Synchronize the owning directory, so creation of the result is durable.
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

/// Synchronize the owning directory so removal of the result is durable.
fn sync_parent(path: &Path) -> Result<(), Failure> {
    std::fs::File::open(
        path.parent()
            .ok_or("result destination needs a parent directory")?,
    )?
    .sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
