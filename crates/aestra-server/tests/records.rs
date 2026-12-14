//! Atomic record visibility under existing-reader and rename-failure schedules.
use aestra_server::{Failure, LocalRecord, Publish};

struct PublicationCase<'a> {
    scenario: &'a str,
}
impl<'a> PublicationCase<'a> {
    fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}
trait Observation {
    fn record(&self) -> Result<serde_json::Value, Failure>;
}
impl Observation for PublicationCase<'_> {
    fn record(&self) -> Result<serde_json::Value, Failure> {
        use std::io::Read;
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("project.json");
        if self.scenario == "failure" {
            std::fs::create_dir(&path)?;
            let failed = LocalRecord::new(&path, b"complete replacement")
                .publish()
                .is_err();
            let entries = std::fs::read_dir(directory.path())?
                .collect::<Result<Vec<_>, _>>()?
                .len();
            return Ok(
                serde_json::json!({"failed":failed,"entries":entries,"original_directory":path.is_dir()}),
            );
        }
        std::fs::write(&path, "original complete record")?;
        let mut reader = std::fs::File::open(&path)?;
        LocalRecord::new(&path, b"replacement complete record").publish()?;
        let mut original = String::new();
        reader.read_to_string(&mut original)?;
        Ok(serde_json::json!({"reader":original,"published":std::fs::read_to_string(path)?}))
    }
}
#[test]
fn preserves_the_complete_original_for_an_already_open_reader() {
    assert_eq!(
        PublicationCase::new("reader")
            .record()
            .expect("publish while a reader owns the old inode"),
        serde_json::json!({"reader":"original complete record","published":"replacement complete record"}),
        "atomic publication must replace the directory entry without truncating an existing reader's record"
    );
}
#[test]
fn removes_pending_files_when_publication_cannot_replace_the_destination() {
    assert_eq!(
        PublicationCase::new("failure")
            .record()
            .expect("force a rename failure"),
        serde_json::json!({"failed":true,"entries":1,"original_directory":true}),
        "failed publication must preserve the original destination and release its pending file"
    );
}
