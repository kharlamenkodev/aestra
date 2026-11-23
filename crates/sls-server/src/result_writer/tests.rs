use super::{Column, CsvResultWriter, ResultSession, ResultWriter, read};
use crate::Failure;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The fixed inputs one written-result observation shares.
struct Sample {
    columns: Vec<Column>,
    provenance: Value,
    configuration: Value,
    rows: Vec<Vec<Value>>,
}
impl Sample {
    fn new() -> Self {
        Self {
            columns: vec![Column::number("gain_dbi", "dBi"), Column::string("branch")],
            provenance: serde_json::from_str::<Value>(
                r#"{"job_id":"job-1","kind":"link.uma-los.timeline"}"#,
            )
            .expect("decode independent JSON reference"),
            configuration: serde_json::from_str::<Value>(
                r#"{"kind":"link.uma-los.timeline","tick_count":3}"#,
            )
            .expect("decode independent JSON reference"),
            rows: vec![
                vec![json!(5.5), json!("pl1")],
                vec![json!(6.25), json!("pl2")],
            ],
        }
    }
    fn many_rows(&self, count: usize) -> Self {
        Self {
            rows: (0..count)
                .map(|index| vec![json!(index), json!("pl1")])
                .collect(),
            ..Self::new()
        }
    }
    fn columns(&self) -> &[Column] {
        &self.columns
    }
    fn provenance(&self) -> &Value {
        &self.provenance
    }
    fn configuration(&self) -> &Value {
        &self.configuration
    }
    fn rows(&self) -> &[Vec<Value>] {
        &self.rows
    }
}

/// One result-writing run, bound to the writer and inputs it will write.
struct WrittenResult<'a> {
    writer: &'a dyn ResultWriter,
    sample: &'a Sample,
}
impl<'a> WrittenResult<'a> {
    fn new(writer: &'a dyn ResultWriter, sample: &'a Sample) -> Self {
        Self { writer, sample }
    }
    /// Write the sample through the writer and decode the produced file.
    fn observe(&self) -> Result<Decoded, Failure> {
        let space = tempfile::tempdir()?;
        let path = space.path().join("result.csv");
        let mut session = self.writer.open(
            &path,
            self.sample.provenance(),
            self.sample.configuration(),
            self.sample.columns(),
        )?;
        for row in self.sample.rows() {
            session.row(row)?;
        }
        session.finish()?;
        let text = std::fs::read_to_string(&path)?;
        drop(space);
        Decoded::new(&text)
    }
}

/// The decoded lines of one written CSV result.
struct Decoded {
    metadata: Vec<String>,
    header: String,
    rows: Vec<String>,
}
impl Decoded {
    fn new(text: &str) -> Result<Self, Failure> {
        let mut lines = text.split("\r\n").map(str::to_owned).collect::<Vec<_>>();
        if lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        let metadata = lines
            .iter()
            .take_while(|line| line.starts_with("# "))
            .cloned()
            .collect::<Vec<_>>();
        let rest = &lines[metadata.len()..];
        Ok(Self {
            metadata,
            header: rest.first().cloned().ok_or("result header missing")?,
            rows: rest[1..].to_vec(),
        })
    }
    fn metadata(&self) -> &[String] {
        &self.metadata
    }
    fn header(&self) -> &str {
        &self.header
    }
    fn rows(&self) -> &[String] {
        &self.rows
    }
}

struct WritesTheMetadataSectionFirstCase;
impl WritesTheMetadataSectionFirstCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let decoded = WrittenResult::new(&CsvResultWriter, &Sample::new())
            .observe()
            .expect("write a CSV result");
        let entries = decoded
            .metadata()
            .iter()
            .map(|line| {
                let entry = line
                    .strip_prefix("# ")
                    .and_then(|entry| entry.split_once(": "))
                    .expect("decode metadata entry");
                (entry.0.to_owned(), entry.1.to_owned())
            })
            .collect::<Vec<_>>();
        (
            json!({
                "keys": entries.iter().map(|(key, _)| key).collect::<Vec<_>>(),
                "provenance": serde_json::from_str::<Value>(&entries[0].1)
                    .expect("decode provenance JSON"),
                "configuration": serde_json::from_str::<Value>(&entries[1].1)
                    .expect("decode configuration JSON"),
            }),
            json!({
                "keys": ["provenance", "configuration"],
                "provenance": {"job_id":"job-1","kind":"link.uma-los.timeline"},
                "configuration": {"kind":"link.uma-los.timeline","tick_count":3},
            }),
        )
    }
}

#[test]
fn writes_the_metadata_section_first() {
    let (observed, expected) = WritesTheMetadataSectionFirstCase.observation();
    assert_eq!(
        observed, expected,
        "the first two lines must be the provenance and configuration, round-tripping as JSON"
    );
}

struct WritesAUnitBearingHeaderCase;
impl WritesAUnitBearingHeaderCase {
    fn observation(&self) -> (String, &'static str) {
        (
            WrittenResult::new(&CsvResultWriter, &Sample::new())
                .observe()
                .expect("write a CSV result")
                .header()
                .to_owned(),
            "gain_dbi [dBi],branch",
        )
    }
}

#[test]
fn writes_a_unit_bearing_header() {
    let (observed, expected) = WritesAUnitBearingHeaderCase.observation();
    assert_eq!(
        observed, expected,
        "the first non-metadata line must carry the unit on gain_dbi and leave branch bare"
    );
}

struct WritesOneRowPerTickInOrderCase;
impl WritesOneRowPerTickInOrderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let sample = Sample::new();
        let decoded = WrittenResult::new(&CsvResultWriter, &sample)
            .observe()
            .expect("write a CSV result");
        (json!(decoded.rows()), json!(["5.5,pl1", "6.25,pl2"]))
    }
}

#[test]
fn writes_one_row_per_tick_in_order() {
    let (observed, expected) = WritesOneRowPerTickInOrderCase.observation();
    assert_eq!(
        observed, expected,
        "each row() call must append exactly one record in call order"
    );
}

struct WritesEveryRowToTheFileCase;
impl WritesEveryRowToTheFileCase {
    fn observation(&self) -> (usize, usize) {
        let sample = Sample::new().many_rows(1000);
        let decoded = WrittenResult::new(&CsvResultWriter, &sample)
            .observe()
            .expect("write a CSV result");
        (decoded.rows().len(), sample.rows().len())
    }
}

#[test]
fn writes_every_row_to_the_file() {
    let (observed, expected) = WritesEveryRowToTheFileCase.observation();
    assert_eq!(
        observed, expected,
        "finish must leave every appended row in the file without the session holding the table"
    );
}

struct RejectsARowWhoseWidthDiffersFromTheColumnsCase;
impl RejectsARowWhoseWidthDiffersFromTheColumnsCase {
    fn observation(&self) -> String {
        let space = tempfile::tempdir().expect("owned result space");
        let path = space.path().join("result.csv");
        let sample = Sample::new();
        let mut session = CsvResultWriter
            .open(
                &path,
                sample.provenance(),
                sample.configuration(),
                sample.columns(),
            )
            .expect("open a CSV session");
        session
            .row(&[json!(1.0), json!("pl1"), json!("extra")])
            .expect_err("reject an over-wide row")
            .to_string()
    }
}

#[test]
fn rejects_a_row_whose_width_differs_from_the_columns() {
    let message = RejectsARowWhoseWidthDiffersFromTheColumnsCase.observation();
    assert!(
        message.contains("width"),
        "a misaligned row must fail with a width error before any finish can publish the file; \
         got: {message}"
    );
}

/// A second `ResultWriter` implementation that records its open inputs to a
/// real file, proving the contract is not CSV-specific.
struct RecordingWriter {
    record_path: PathBuf,
}

struct RecordingSession;

impl ResultWriter for RecordingWriter {
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure> {
        std::fs::write(
            &self.record_path,
            serde_json::to_vec(&json!({
                "path": path,
                "provenance": provenance,
                "configuration": configuration,
                "columns": columns.iter().map(|column| column.key.clone()).collect::<Vec<_>>(),
            }))?,
        )?;
        Ok(Box::new(RecordingSession))
    }
}

impl ResultSession for RecordingSession {
    fn row(&mut self, _values: &[Value]) -> Result<(), Failure> {
        Ok(())
    }
    fn finish(&mut self) -> Result<(), Failure> {
        Ok(())
    }
}

struct ProvesTheWriterContractIsPolymorphicCase;
impl ProvesTheWriterContractIsPolymorphicCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let space = tempfile::tempdir().expect("owned record space");
        let writer = RecordingWriter {
            record_path: space.path().join("open-record.json"),
        };
        let sample = Sample::new();
        writer
            .open(
                Path::new("elsewhere/result.out"),
                sample.provenance(),
                sample.configuration(),
                sample.columns(),
            )
            .expect("open through the recording double");
        (
            serde_json::from_slice::<Value>(
                &std::fs::read(&writer.record_path).expect("read the recorded open inputs"),
            )
            .expect("decode the recorded open inputs"),
            json!({
                "path": "elsewhere/result.out",
                "provenance": {"job_id":"job-1","kind":"link.uma-los.timeline"},
                "configuration": {"kind":"link.uma-los.timeline","tick_count":3},
                "columns": ["gain_dbi", "branch"],
            }),
        )
    }
}

#[test]
fn proves_the_writer_contract_is_polymorphic() {
    let (observed, expected) = ProvesTheWriterContractIsPolymorphicCase.observation();
    assert_eq!(
        observed, expected,
        "open must be the single format-agnostic seam, provable by a non-CSV double"
    );
}

struct ReadsBackAWrittenCsvCase;
impl ReadsBackAWrittenCsvCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let space = tempfile::tempdir().expect("owned result space");
        let path = space.path().join("result.csv");
        let sample = Sample::new();
        let mut session = CsvResultWriter
            .open(
                &path,
                sample.provenance(),
                sample.configuration(),
                sample.columns(),
            )
            .expect("open a CSV session");
        for row in sample.rows() {
            session.row(row).expect("append one row");
        }
        session.finish().expect("finish the result");
        let csv = read(&path).expect("read the written CSV back");
        (
            json!({
                "provenance": csv.provenance,
                "configuration": csv.configuration,
                "header": csv.header,
                "rows": csv.rows,
            }),
            json!({
                "provenance": {"job_id":"job-1","kind":"link.uma-los.timeline"},
                "configuration": {"kind":"link.uma-los.timeline","tick_count":3},
                "header": ["gain_dbi [dBi]", "branch"],
                "rows": [["5.5", "pl1"], ["6.25", "pl2"]],
            }),
        )
    }
}

/// One written-then-read identity cell through the real writer and reader.
struct IdentityRoundTrip<'a> {
    ue_id: &'a str,
}
impl IdentityRoundTrip<'_> {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let space = tempfile::tempdir().expect("owned result space");
        let path = space.path().join("result.csv");
        let provenance = Sample::new().provenance().clone();
        let configuration = Sample::new().configuration().clone();
        let columns = vec![Column::number("tick", "1"), Column::string("ue_id")];
        let mut session = CsvResultWriter
            .open(&path, &provenance, &configuration, &columns)
            .expect("open a CSV session");
        session
            .row(&[json!(0), json!(self.ue_id)])
            .expect("append the identity row");
        session.finish().expect("finish the result");
        let csv = read(&path).expect("read the written CSV back");
        (json!(csv.rows), json!([["0", self.ue_id]]))
    }
}

#[test]
fn round_trips_an_ordinary_ue_identity() {
    assert_eq!(
        IdentityRoundTrip { ue_id: "ue_1" }.observation(),
        (json!([["0", "ue_1"]]), json!([["0", "ue_1"]])),
        "an ordinary identity must round-trip through the writer and the reader"
    );
}

#[test]
fn round_trips_a_comma_delimited_ue_identity() {
    assert_eq!(
        IdentityRoundTrip { ue_id: "ue,1" }.observation(),
        (json!([["0", "ue,1"]]), json!([["0", "ue,1"]])),
        "a comma-bearing identity must survive RFC 4180 quoting and framing"
    );
}

#[test]
fn round_trips_a_quote_delimited_ue_identity() {
    assert_eq!(
        IdentityRoundTrip { ue_id: "ue\"1" }.observation(),
        (json!([["0", "ue\"1"]]), json!([["0", "ue\"1"]])),
        "a quote-bearing identity must survive doubled-quote encoding and decoding"
    );
}

#[test]
fn round_trips_a_newline_ue_identity() {
    assert_eq!(
        IdentityRoundTrip { ue_id: "ue\n1" }.observation(),
        (json!([["0", "ue\n1"]]), json!([["0", "ue\n1"]])),
        "an embedded line ending must not split the identity record during framing"
    );
}

#[test]
fn read_round_trips_a_written_csv() {
    let (observed, expected) = ReadsBackAWrittenCsvCase.observation();
    assert_eq!(
        observed, expected,
        "the read path must mirror the writer exactly: metadata values, header and rows"
    );
}
