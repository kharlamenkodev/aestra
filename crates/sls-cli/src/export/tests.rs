use super::{Export, ExportFiles, Selection};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpFailure, Raw};

const JOB: &str = "9c384ad3-17f8-42a3-ab88-31c15d9249c2";
const PROJECT: &str = "df577ef8-51ba-4775-8db2-eb7f18810245";
const MANIFEST: &str = "{\"schema_version\":1}";
const JSON_EXPORT: &str = "{\"manifest\":{},\"rows\":[]}";
const CSV_EXPORT: &str = "index [1]\r\n0\r\n";
const PROBLEM: &str = "{\"code\":\"unavailable\"}";

struct FakeClient {
    project_status: u16,
    manifest_status: u16,
    json_status: u16,
    csv_status: u16,
    contacts: std::cell::Cell<usize>,
}
impl FakeClient {
    fn successful() -> Self {
        Self {
            project_status: 200,
            manifest_status: 200,
            json_status: 200,
            csv_status: 200,
            contacts: std::cell::Cell::new(0),
        }
    }
    fn with(project_status: u16, manifest_status: u16, json_status: u16, csv_status: u16) -> Self {
        Self {
            project_status,
            manifest_status,
            json_status,
            csv_status,
            contacts: std::cell::Cell::new(0),
        }
    }
    fn contacts(&self) -> usize {
        self.contacts.get()
    }
}
impl Exchange for FakeClient {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        _body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure> {
        self.contacts.set(self.contacts.get() + 1);
        if method != "POST" || path != "/v1/projects" {
            return Err(HttpFailure::UnsupportedMethod);
        }
        if self.project_status == 200 {
            Ok((200, json!({"id":PROJECT,"root":"/project"})))
        } else {
            Ok((
                self.project_status,
                serde_json::from_str::<Value>(r#"{"code":"invalid_project_root"}"#)
                    .expect("decode independent JSON reference"),
            ))
        }
    }
}
impl Raw for FakeClient {
    fn raw(&self, path: &str) -> Result<(u16, Vec<u8>), HttpFailure> {
        self.contacts.set(self.contacts.get() + 1);
        let (status, body) = if path.ends_with("/manifest") {
            (self.manifest_status, MANIFEST)
        } else if path.ends_with("/export?format=csv") {
            (self.csv_status, CSV_EXPORT)
        } else if path.ends_with("/export") {
            (self.json_status, JSON_EXPORT)
        } else {
            return Err(HttpFailure::UnsupportedMethod);
        };
        let body = if status == 200 { body } else { PROBLEM };
        Ok((status, body.as_bytes().to_vec()))
    }
}

struct ExportCase {
    client: FakeClient,
    selection: Selection,
}
impl ExportCase {
    fn new(client: FakeClient, selection: Selection) -> Self {
        Self { client, selection }
    }
    fn run(&self) -> Result<Written, Failure> {
        self.run_with(JOB)
    }
    fn contacts(&self) -> usize {
        self.client.contacts()
    }
    fn failure_files(&self) -> (String, Vec<String>) {
        let project = tempfile::tempdir().expect("project directory");
        let output = tempfile::tempdir().expect("output directory");
        let export = Export::new(
            &self.client,
            &self.client,
            project.path(),
            JOB,
            self.selection,
            output.path(),
        );
        let error = export.files().expect_err("export must fail").to_string();
        let mut files = std::fs::read_dir(output.path())
            .expect("read output directory")
            .map(|entry| {
                entry
                    .expect("output entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>();
        files.sort();
        (error, files)
    }
    fn run_with(&self, job_id: &str) -> Result<Written, Failure> {
        let project = tempfile::tempdir()?;
        let output = tempfile::tempdir()?;
        let export = Export::new(
            &self.client,
            &self.client,
            project.path(),
            job_id,
            self.selection,
            output.path(),
        );
        let files = export.files()?;
        Ok(Written {
            files,
            _project: project,
            _output: output,
        })
    }
}

#[derive(Debug)]
struct Written {
    files: Vec<std::path::PathBuf>,
    _project: tempfile::TempDir,
    _output: tempfile::TempDir,
}
impl Written {
    fn observation(&self) -> Result<Value, Failure> {
        let mut object = serde_json::Map::new();
        for path in &self.files {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("export file name missing")?;
            object.insert(
                name.to_owned(),
                Value::String(std::fs::read_to_string(path)?),
            );
        }
        Ok(Value::Object(object))
    }
}

struct WritesTheManifestAndBothRepresentationsForTheMonitorCase;
impl WritesTheManifestAndBothRepresentationsForTheMonitorCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::successful(), Selection::All)
                    .run()
                    .expect("write all export files")
                    .observation()
                    .expect("read written export files")
            ),
            json!(
                json!({ format!("{JOB}.manifest.json"):MANIFEST, format!("{JOB}.json"):JSON_EXPORT, format!("{JOB}.csv"):CSV_EXPORT })
            ),
        )
    }
}

#[test]
fn writes_the_manifest_and_both_representations_for_the_monitor() {
    let (observed, expected) =
        WritesTheManifestAndBothRepresentationsForTheMonitorCase.observation();
    assert_eq!(
        observed, expected,
        "the monitor export must write JSON, CSV and their manifest"
    );
}

struct WritesOnlyJsonAndTheManifestForAJsonSelectionCase;
impl WritesOnlyJsonAndTheManifestForAJsonSelectionCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::successful(), Selection::Json)
                    .run()
                    .expect("write the JSON export")
                    .observation()
                    .expect("read written JSON export files")
            ),
            json!(
                json!({ format!("{JOB}.manifest.json"):MANIFEST, format!("{JOB}.json"):JSON_EXPORT })
            ),
        )
    }
}

#[test]
fn writes_only_json_and_the_manifest_for_a_json_selection() {
    let (observed, expected) = WritesOnlyJsonAndTheManifestForAJsonSelectionCase.observation();
    assert_eq!(
        observed, expected,
        "a JSON selection must not write a CSV file"
    );
}

struct WritesOnlyCsvAndTheManifestForACsvSelectionCase;
impl WritesOnlyCsvAndTheManifestForACsvSelectionCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::successful(), Selection::Csv)
                    .run()
                    .expect("write the CSV export")
                    .observation()
                    .expect("read written CSV export files")
            ),
            json!(
                json!({ format!("{JOB}.manifest.json"):MANIFEST, format!("{JOB}.csv"):CSV_EXPORT })
            ),
        )
    }
}

#[test]
fn writes_only_csv_and_the_manifest_for_a_csv_selection() {
    let (observed, expected) = WritesOnlyCsvAndTheManifestForACsvSelectionCase.observation();
    assert_eq!(
        observed, expected,
        "a CSV selection must not write a JSON export file"
    );
}

struct ReportsAProjectOpenFailureCase;
impl ReportsAProjectOpenFailureCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::with(422, 200, 200, 200), Selection::Json)
                    .run()
                    .expect_err("reject a failed project open")
                    .to_string()
            ),
            json!("open project failed (422): {\"code\":\"invalid_project_root\"}"),
        )
    }
}

#[test]
fn reports_a_project_open_failure() {
    let (observed, expected) = ReportsAProjectOpenFailureCase.observation();
    assert_eq!(
        observed, expected,
        "a failed project open must preserve the structured public error"
    );
}

struct ReportsAManifestFailureWithoutWritingFilesCase;
impl ReportsAManifestFailureWithoutWritingFilesCase {
    fn observation(&self) -> (String, Vec<String>) {
        ExportCase::new(FakeClient::with(200, 409, 200, 200), Selection::Json).failure_files()
    }
}

#[test]
fn reports_a_manifest_failure_without_writing_files() {
    let (error, files) = ReportsAManifestFailureWithoutWritingFilesCase.observation();
    assert_eq!(
        (error.as_str(), files),
        (
            "manifest export failed (409): {\"code\":\"unavailable\"}",
            Vec::<String>::new()
        ),
        "a non-200 manifest must stop before any export file is written"
    );
}

struct ReportsAJsonExportFailureCase;
impl ReportsAJsonExportFailureCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::with(200, 200, 500, 200), Selection::Json)
                    .run()
                    .expect_err("reject a failed JSON export")
                    .to_string()
            ),
            json!("JSON export failed (500): {\"code\":\"unavailable\"}"),
        )
    }
}

#[test]
fn reports_a_json_export_failure() {
    let (observed, expected) = ReportsAJsonExportFailureCase.observation();
    assert_eq!(
        observed, expected,
        "a failed JSON representation must not become a partial export"
    );
}

struct ReportsACsvExportFailureCase;
impl ReportsACsvExportFailureCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ExportCase::new(FakeClient::with(200, 200, 200, 500), Selection::Csv)
                    .run()
                    .expect_err("reject a failed CSV export")
                    .to_string()
            ),
            json!("CSV export failed (500): {\"code\":\"unavailable\"}"),
        )
    }
}

#[test]
fn reports_a_csv_export_failure() {
    let (observed, expected) = ReportsACsvExportFailureCase.observation();
    assert_eq!(
        observed, expected,
        "a failed CSV representation must not become a partial export"
    );
}

struct RejectsAMalformedJobIdentifierBeforeContactingTheServiceCase;
impl RejectsAMalformedJobIdentifierBeforeContactingTheServiceCase {
    fn observation(&self) -> (usize, String) {
        let case = ExportCase::new(FakeClient::successful(), Selection::Json);
        let error = case
            .run_with("not-a-uuid")
            .expect_err("reject a malformed job identifier")
            .to_string();
        (case.contacts(), error)
    }
}

#[test]
fn rejects_a_malformed_job_identifier_before_contacting_the_service() {
    let (contacts, error) =
        RejectsAMalformedJobIdentifierBeforeContactingTheServiceCase.observation();
    assert_eq!(
        (contacts, error.as_str()),
        (0, "invalid character: found `n` at 0"),
        "a malformed job identifier must fail before any service contact"
    );
}
