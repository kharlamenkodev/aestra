use crate::{Failure, LocalRecord, Publish};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

/// Canonical project selection behavior.
pub trait Directory {
    /// Resolve an existing absolute directory, rejecting files and relative inputs.
    fn canonical(&self) -> Result<PathBuf, Failure>;
}

/// A project directory selected by a client, independent of the server's working directory.
pub struct ProjectDirectory<'a> {
    root: &'a Path,
}

impl<'a> ProjectDirectory<'a> {
    /// Bind the selected path without touching the filesystem.
    pub fn new(root: &'a Path) -> Self {
        Self { root }
    }
}

impl Directory for ProjectDirectory<'_> {
    fn canonical(&self) -> Result<PathBuf, Failure> {
        if !self.root.is_absolute() {
            return Err("project root must be absolute".into());
        }
        let root = self.root.canonicalize()?;
        if !root.is_dir() {
            return Err("project root must be a directory".into());
        }
        Ok(root)
    }
}

/// Outcome of initializing a project store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Initialization {
    /// A fresh identity record was written.
    Created,
    /// A valid existing identity record was preserved.
    Existing,
}

/// Offline project store initialization contract.
pub trait Initialize {
    /// Create the store and its identity record, preserving a valid existing identity.
    fn initialize(&self) -> Result<Initialization, Failure>;
}

/// Initialization of the project store inside one selected root directory.
pub struct ProjectInitialization<'a> {
    root: &'a Path,
}

impl<'a> ProjectInitialization<'a> {
    /// Bind the selected root without touching the filesystem.
    pub fn new(root: &'a Path) -> Self {
        Self { root }
    }
}

impl Initialize for ProjectInitialization<'_> {
    fn initialize(&self) -> Result<Initialization, Failure> {
        let canonical = ProjectDirectory::new(self.root).canonical()?;
        let store = canonical.join(".aestra");
        std::fs::create_dir_all(&store)?;
        let path = store.join("project.json");
        let initialization = match std::fs::read(&path) {
            Ok(bytes) => {
                StoredIdentity::new(&bytes, &canonical).check()?;
                Initialization::Existing
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
                let root = canonical.to_str().ok_or("project root must be UTF-8")?;
                let identity = FreshIdentity::new(root).record()?;
                LocalRecord::new(&path, &serde_json::to_vec(&identity)?).publish()?;
                Initialization::Created
            }
            Err(cause) => return Err(cause.into()),
        };
        std::fs::create_dir_all(store.join("jobs"))?;
        Ok(initialization)
    }
}

/// The single source of a fresh on-disk project identity record.
pub(crate) trait Identity {
    /// Produce the versioned identity record for a canonical root.
    fn record(&self) -> Result<Value, Failure>;
}

/// A fresh identity record for one canonical project root.
pub(crate) struct FreshIdentity<'a> {
    root: &'a str,
}

impl<'a> FreshIdentity<'a> {
    /// Bind the canonical root without generating the record.
    pub(crate) fn new(root: &'a str) -> Self {
        Self { root }
    }
}

impl Identity for FreshIdentity<'_> {
    fn record(&self) -> Result<Value, Failure> {
        Ok(
            json!({"record_version":1,"id":Uuid::new_v4(),"root":self.root,
            "created_at":OffsetDateTime::now_utc().format(&Rfc3339)?}),
        )
    }
}

/// Validation of a stored identity record against its canonical root.
pub(crate) trait IdentityCheck {
    /// Accept only a supported record bound to the canonical root.
    fn check(&self) -> Result<(), Failure>;
}

/// A stored identity record observed against its canonical project root.
pub(crate) struct StoredIdentity<'a> {
    bytes: &'a [u8],
    root: &'a Path,
}

impl<'a> StoredIdentity<'a> {
    /// Bind the stored bytes and canonical root without parsing them.
    pub(crate) fn new(bytes: &'a [u8], root: &'a Path) -> Self {
        Self { bytes, root }
    }
}

impl IdentityCheck for StoredIdentity<'_> {
    fn check(&self) -> Result<(), Failure> {
        let record: Record = serde_json::from_slice(self.bytes)?;
        if record.record_version != 1 || record.root.as_os_str() != self.root.as_os_str() {
            return Err("unsupported project version or moved project root".into());
        }
        OffsetDateTime::parse(&record.created_at, &Rfc3339)?;
        Ok(())
    }
}

/// Wire record of the on-disk project identity; a serialization boundary only.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    record_version: u32,
    #[serde(rename = "id")]
    _id: Uuid,
    root: PathBuf,
    created_at: String,
}

#[cfg(test)]
mod tests {
    use super::{
        Directory, Initialization, Initialize, ProjectDirectory, ProjectInitialization, Record,
    };
    use crate::Failure;
    use std::path::Path;

    trait Observation {
        fn agrees(&self) -> Result<bool, Failure>;
    }
    struct SelectedRoot<'a> {
        scenario: &'a str,
    }
    impl<'a> SelectedRoot<'a> {
        fn new(scenario: &'a str) -> Self {
            Self { scenario }
        }
    }
    impl Observation for SelectedRoot<'_> {
        fn agrees(&self) -> Result<bool, Failure> {
            let directory = tempfile::tempdir()?;
            match self.scenario {
                "relative" => Ok(ProjectDirectory::new(Path::new("relative"))
                    .canonical()
                    .is_err()),
                "missing" => Ok(ProjectDirectory::new(&directory.path().join("absent"))
                    .canonical()
                    .is_err()),
                "file" => {
                    let path = directory.path().join("file");
                    std::fs::write(&path, "not a directory")?;
                    Ok(ProjectDirectory::new(&path).canonical().is_err())
                }
                _ => {
                    let alias = directory.path().join("alias");
                    let root = directory.path().join("project");
                    std::fs::create_dir(&root)?;
                    std::os::unix::fs::symlink(&root, &alias)?;
                    Ok(ProjectDirectory::new(&alias).canonical()? == root.canonicalize()?)
                }
            }
        }
    }

    trait Evidence<T> {
        fn observed(&self) -> Result<T, Failure>;
    }

    struct Store {
        directory: tempfile::TempDir,
        root: std::path::PathBuf,
    }
    impl Store {
        fn base(&self) -> Result<std::path::PathBuf, Failure> {
            Ok(self.directory.path().canonicalize()?)
        }
        fn record(&self) -> Result<Record, Failure> {
            Ok(serde_json::from_slice(&std::fs::read(
                self.root.join(".aestra/project.json"),
            )?)?)
        }
    }
    struct InitializedStore;
    impl InitializedStore {
        fn compose(&self) -> Result<Store, Failure> {
            let directory = tempfile::tempdir()?;
            let root = directory.path().canonicalize()?.join("project");
            std::fs::create_dir(&root)?;
            ProjectInitialization::new(&root).initialize()?;
            Ok(Store { directory, root })
        }
    }
    struct SeededStore;
    impl SeededStore {
        fn compose(&self) -> Result<Store, Failure> {
            let directory = tempfile::tempdir()?;
            let root = directory.path().canonicalize()?.join("project");
            std::fs::create_dir_all(root.join(".aestra"))?;
            let identity = serde_json::json!({
                "record_version": 1,
                "id": "0f3c9a52-7d1e-4b6a-9c8d-2e5f1a4b7c9d",
                "root": root,
                "created_at": "2026-01-02T03:04:05Z",
            });
            std::fs::write(
                root.join(".aestra/project.json"),
                serde_json::to_vec(&identity)?,
            )?;
            Ok(Store { directory, root })
        }
    }
    struct Refusal {
        initialization: Result<Initialization, Failure>,
    }
    impl Refusal {
        fn new(initialization: Result<Initialization, Failure>) -> Self {
            Self { initialization }
        }
        fn report(&self) -> Result<String, Failure> {
            match &self.initialization {
                Ok(outcome) => Ok(format!("initialized: {outcome:?}")),
                Err(refusal) => Ok(refusal.to_string()),
            }
        }
    }

    struct FreshOutcome;
    impl Evidence<Initialization> for FreshOutcome {
        fn observed(&self) -> Result<Initialization, Failure> {
            let directory = tempfile::tempdir()?;
            ProjectInitialization::new(directory.path()).initialize()
        }
    }
    struct StoreEntries;
    impl Evidence<Vec<String>> for StoreEntries {
        fn observed(&self) -> Result<Vec<String>, Failure> {
            let store = InitializedStore.compose()?;
            let mut entries = std::fs::read_dir(store.root.join(".aestra"))?
                .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
                .collect::<Result<Vec<String>, Failure>>()?;
            entries.sort();
            Ok(entries)
        }
    }
    struct RootBinding;
    impl Evidence<std::path::PathBuf> for RootBinding {
        fn observed(&self) -> Result<std::path::PathBuf, Failure> {
            let store = InitializedStore.compose()?;
            Ok(store
                .record()?
                .root
                .strip_prefix(store.base()?)?
                .to_path_buf())
        }
    }
    struct CreationTime;
    impl Evidence<String> for CreationTime {
        fn observed(&self) -> Result<String, Failure> {
            Ok(InitializedStore.compose()?.record()?.created_at)
        }
    }
    struct SeededOutcome;
    impl Evidence<Initialization> for SeededOutcome {
        fn observed(&self) -> Result<Initialization, Failure> {
            let store = SeededStore.compose()?;
            ProjectInitialization::new(&store.root).initialize()
        }
    }
    struct PreservedIdentity;
    impl Evidence<String> for PreservedIdentity {
        fn observed(&self) -> Result<String, Failure> {
            let store = SeededStore.compose()?;
            ProjectInitialization::new(&store.root).initialize()?;
            let identity: serde_json::Value =
                serde_json::from_slice(&std::fs::read(store.root.join(".aestra/project.json"))?)?;
            Ok(identity["id"]
                .as_str()
                .ok_or("project ID missing")?
                .to_owned())
        }
    }
    struct RelativeRefusal;
    impl Evidence<String> for RelativeRefusal {
        fn observed(&self) -> Result<String, Failure> {
            Refusal::new(ProjectInitialization::new(Path::new("relative")).initialize()).report()
        }
    }
    struct FileRefusal;
    impl Evidence<String> for FileRefusal {
        fn observed(&self) -> Result<String, Failure> {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("file");
            std::fs::write(&path, "not a directory")?;
            Refusal::new(ProjectInitialization::new(&path).initialize()).report()
        }
    }

    #[test]
    fn binds_the_identity_to_the_canonical_project_root() {
        assert_eq!(
            RootBinding
                .observed()
                .expect("initialize and read the identity"),
            std::path::PathBuf::from("project"),
            "the written identity must bind the canonical project root"
        );
    }
    #[test]
    fn records_the_creation_time_in_rfc3339() {
        assert_eq!(
            time::OffsetDateTime::parse(
                &CreationTime.observed().expect("read the identity"),
                &time::format_description::well_known::Rfc3339,
            )
            .map(|_| ()),
            Ok(()),
            "the identity creation time must be an RFC 3339 timestamp"
        );
    }
    #[test]
    fn creates_the_store_entries_consumed_by_the_server() {
        assert_eq!(
            StoreEntries.observed().expect("initialize the store"),
            ["jobs", "project.json"],
            "initialization must create the job store and the identity record"
        );
    }
    #[test]
    fn reports_a_fresh_initialization_as_created() {
        assert_eq!(
            FreshOutcome.observed().expect("initialize a fresh project"),
            Initialization::Created,
            "a first initialization must report a created identity"
        );
    }
    #[test]
    fn reports_a_seeded_project_as_existing() {
        assert_eq!(
            SeededOutcome
                .observed()
                .expect("initialize a seeded project"),
            Initialization::Existing,
            "repeated initialization must report the existing project"
        );
    }
    #[test]
    fn preserves_the_seeded_identity_on_repeated_initialization() {
        assert_eq!(
            PreservedIdentity
                .observed()
                .expect("reinitialize a seeded project"),
            "0f3c9a52-7d1e-4b6a-9c8d-2e5f1a4b7c9d",
            "repeated initialization must not replace the existing identity"
        );
    }
    #[test]
    fn rejects_initialization_of_a_relative_root() {
        assert_eq!(
            RelativeRefusal.observed().expect("reject a relative root"),
            "project root must be absolute",
            "initialization must not invent a project from a relative root"
        );
    }
    #[test]
    fn rejects_initialization_of_a_file_root() {
        assert_eq!(
            FileRefusal.observed().expect("reject a file root"),
            "project root must be a directory",
            "initialization must require a directory root"
        );
    }

    #[test]
    fn resolves_symlink_aliases_to_the_same_project_root() {
        assert!(
            SelectedRoot::new("alias")
                .agrees()
                .expect("resolve owned directory aliases"),
            "symlink aliases must share one canonical project identity"
        );
    }
    #[test]
    fn rejects_relative_selection() {
        assert!(
            SelectedRoot::new("relative")
                .agrees()
                .expect("reject relative input"),
            "a selected project must be absolute"
        );
    }
    #[test]
    fn rejects_missing_directories() {
        assert!(
            SelectedRoot::new("missing")
                .agrees()
                .expect("reject missing input"),
            "project selection must not invent directories"
        );
    }
    #[test]
    fn rejects_file_roots() {
        assert!(
            SelectedRoot::new("file").agrees().expect("reject a file"),
            "a project root must represent a directory"
        );
    }
}
