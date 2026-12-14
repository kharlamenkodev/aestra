use crate::jobs::{JobRecovery, Jobs};
use crate::project::{FreshIdentity, Identity, IdentityCheck, StoredIdentity};
use crate::record_schema::ObservationSchemas;
use crate::{Directory, Failure, LocalRecord, ProjectDirectory, Publish};
use serde_json::Value;
use std::fs::File;
use std::path::Path;
use uuid::Uuid;

pub(crate) trait ProjectStore {
    fn open(
        &self,
        root: &Path,
        boot: Uuid,
        schema: &ObservationSchemas,
    ) -> Result<(u16, Value, Option<File>), Failure>;
    fn project(&self, id: &str) -> Result<Value, Failure>;
    fn busy(&self) -> Result<bool, Failure>;
}
pub(crate) trait AdmissionOrder {
    fn sequence(&self) -> Result<u64, Failure>;
}
pub(crate) struct Projects<'a> {
    directory: &'a Path,
}
impl<'a> Projects<'a> {
    pub(crate) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
    fn registrations(&self) -> Result<Vec<Value>, Failure> {
        let mut projects = Vec::new();
        for entry in std::fs::read_dir(self.directory)? {
            let entry = entry?;
            if entry.path().extension().is_none() && entry.file_type()?.is_file() {
                Uuid::parse_str(
                    entry
                        .file_name()
                        .to_str()
                        .ok_or("invalid project filename")?,
                )?;
                projects.push(serde_json::from_slice(&std::fs::read(entry.path())?)?);
            }
        }
        Ok(projects)
    }
}
impl ProjectStore for Projects<'_> {
    fn open(
        &self,
        root: &Path,
        boot: Uuid,
        schema: &ObservationSchemas,
    ) -> Result<(u16, Value, Option<File>), Failure> {
        let canonical = ProjectDirectory::new(root).canonical()?;
        let root = canonical.to_str().ok_or("project root must be UTF-8")?;
        for project in self.registrations()? {
            if project["root"] == root {
                return Ok((200, project, None));
            }
        }
        let store = canonical.join(".aestra");
        std::fs::create_dir_all(&store)?;
        let lease = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(store.join("store.lock"))?;
        lease.try_lock()?;
        let path = store.join("project.json");
        let (status, project) = match std::fs::read(&path) {
            Ok(bytes) => {
                StoredIdentity::new(&bytes, &canonical).check()?;
                (200, serde_json::from_slice::<Value>(&bytes)?)
            }
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
                if store.join("jobs").try_exists()? {
                    return Err(
                        "project identity metadata is missing; existing run storage was preserved"
                            .into(),
                    );
                }
                let project = FreshIdentity::new(root).record()?;
                LocalRecord::new(&path, &serde_json::to_vec(&project)?).publish()?;
                (201, project)
            }
            Err(cause) => return Err(cause.into()),
        };
        let id = project["id"].as_str().ok_or("project ID missing")?;
        let jobs = store.join("jobs");
        std::fs::create_dir_all(&jobs)?;
        Jobs::new(&jobs, schema).recover(id, boot)?;
        LocalRecord::new(&self.directory.join(id), &serde_json::to_vec(&project)?).publish()?;
        Ok((status, project, Some(lease)))
    }
    fn project(&self, id: &str) -> Result<Value, Failure> {
        let id = Uuid::parse_str(id)?;
        Ok(serde_json::from_slice(&std::fs::read(
            self.directory.join(id.to_string()),
        )?)?)
    }
    fn busy(&self) -> Result<bool, Failure> {
        use crate::jobs::{ActiveJobs, JobActivity};
        for project in self.registrations()? {
            let root = project["root"].as_str().ok_or("project root missing")?;
            if ActiveJobs::new(&Path::new(root).join(".aestra/jobs")).busy()? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
impl AdmissionOrder for Projects<'_> {
    fn sequence(&self) -> Result<u64, Failure> {
        let path = self.directory.join("admission.sequence");
        let previous = match std::fs::read_to_string(&path) {
            Ok(bytes) => bytes.parse::<u64>()?,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => 0,
            Err(cause) => return Err(cause.into()),
        };
        let next = previous
            .checked_add(1)
            .ok_or("admission sequence exhausted")?;
        LocalRecord::new(&path, next.to_string().as_bytes()).publish()?;
        Ok(next)
    }
}
