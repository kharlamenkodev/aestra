//! Directory listing contracts for the project picker.
use crate::support::resources::{Boot, OwnedServer, Readiness};
use crate::support::space::{RuntimeSpace, TemporaryStorage};
use serde_json::{Value, json};
use sls_server::{Failure, HttpService, Service};
use std::sync::mpsc;
use std::time::Duration;

/// One `/v1/fs` observation against an owned boot with a temporary home.
struct FsQuery<'a> {
    path: Option<&'a str>,
}

impl<'a> FsQuery<'a> {
    fn new(path: Option<&'a str>) -> Self {
        Self { path }
    }

    fn observe(&self) -> Result<Value, Failure> {
        let runtime = RuntimeSpace::new("sls fs runtime ").directory()?;
        let home = tempfile::tempdir()?;
        let home_path = home.path().canonicalize()?;
        let home_label = home_path.to_string_lossy().into_owned();
        let service_path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            HttpService::new(&service_path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(sender))
        });
        let server = OwnedServer::new(runtime, home, thread, receiver);
        let record = server.record()?;
        let query = self
            .path
            .map(|path| format!("?path={}", percent_encode(path)))
            .unwrap_or_default();
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(format!("http://127.0.0.1:{}/v1/fs{}", record.port, query))
            .call()?;
        let status = response.status().as_u16();
        let body: Value = response.body_mut().read_json()?;
        Ok(json!({"status": status, "body": body, "home": home_label}))
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'/' | b'~') {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn canonical(path: &std::path::Path) -> Result<String, Failure> {
    Ok(path.canonicalize()?.to_string_lossy().into_owned())
}

#[test]
fn lists_a_directory_sorted_directories_first() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    std::fs::create_dir(fixture.path().join("zeta")).expect("create a directory");
    std::fs::create_dir(fixture.path().join("beta")).expect("create a directory");
    std::fs::write(fixture.path().join("alpha"), "").expect("create a file");
    let path = canonical(fixture.path()).expect("canonicalize the fixture");
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("list the fixture");
    assert_eq!(
        (
            observed["status"].clone(),
            observed["body"]["entries"].clone()
        ),
        (
            json!(200),
            json!([
                {"name":"beta","is_dir":true},
                {"name":"zeta","is_dir":true},
                {"name":"alpha","is_dir":false}
            ])
        ),
        "directories must sort first, then entries by name"
    );
}

#[test]
fn defaults_to_the_home_directory_without_a_query() {
    let observed = FsQuery::new(None).observe().expect("list the home");
    assert_eq!(
        observed["body"]["path"], observed["home"],
        "an absent query must select the bound home directory"
    );
}

#[test]
fn reports_the_parent_path_of_the_listed_directory() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    std::fs::create_dir(fixture.path().join("child")).expect("create a child");
    let path = canonical(&fixture.path().join("child")).expect("canonicalize the child");
    let expected = canonical(fixture.path()).expect("canonicalize the fixture");
    let observed = FsQuery::new(Some(&path)).observe().expect("list the child");
    assert_eq!(
        observed["body"]["parent"],
        json!(expected),
        "the listing must report the listed directory's parent"
    );
}

#[test]
fn rejects_a_relative_path_as_invalid_path() {
    let observed = FsQuery::new(Some("relative"))
        .observe()
        .expect("probe a relative path");
    assert_eq!(
        [observed["status"].clone(), observed["body"]["code"].clone()],
        [json!(422), json!("invalid_path")],
        "a relative listing path must be rejected"
    );
}

#[test]
fn rejects_a_dot_dot_segment_as_invalid_path() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    let path = format!("{}/..", canonical(fixture.path()).expect("canonicalize"));
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("probe a traversal path");
    assert_eq!(
        [observed["status"].clone(), observed["body"]["code"].clone()],
        [json!(422), json!("invalid_path")],
        "a `..` segment must be rejected"
    );
}

#[test]
fn rejects_a_symlinked_path_as_invalid_path() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    let link = fixture.path().join("linked");
    std::os::unix::fs::symlink(fixture.path(), &link).expect("create a symlink");
    let path = link.to_string_lossy().into_owned();
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("probe a symlinked path");
    assert_eq!(
        [observed["status"].clone(), observed["body"]["code"].clone()],
        [json!(422), json!("invalid_path")],
        "a symlinked listing path must be rejected"
    );
}

#[test]
fn rejects_a_file_path_as_invalid_path() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    let file = fixture.path().join("plain");
    std::fs::write(&file, "").expect("create a file");
    let path = canonical(&file).expect("canonicalize the file");
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("probe a file path");
    assert_eq!(
        [observed["status"].clone(), observed["body"]["code"].clone()],
        [json!(422), json!("invalid_path")],
        "a non-directory listing path must be rejected"
    );
}

#[test]
fn decodes_percent_escaped_path_names() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    std::fs::create_dir(fixture.path().join("with space")).expect("create a directory");
    let path = format!(
        "{}/with space",
        canonical(fixture.path()).expect("canonicalize")
    );
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("list an escaped path");
    assert_eq!(
        observed["body"]["path"],
        json!(path),
        "a percent-escaped path must be decoded before listing"
    );
}

#[test]
fn keeps_listing_entries_without_following_symlinks() {
    let fixture = tempfile::tempdir().expect("create a fixture");
    let outside = tempfile::tempdir().expect("create an outside directory");
    std::os::unix::fs::symlink(outside.path(), fixture.path().join("linked"))
        .expect("create a symlink");
    let path = canonical(fixture.path()).expect("canonicalize the fixture");
    let observed = FsQuery::new(Some(&path))
        .observe()
        .expect("list the fixture");
    assert_eq!(
        observed["body"]["entries"],
        json!([{"name":"linked","is_dir":false}]),
        "a symlinked subdirectory entry must report is_dir false"
    );
}
