use crate::Execution;
use sls_server::{Exchange, Failure, Raw};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// The export representations a first-party client requests.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selection {
    Json,
    Csv,
    All,
}

struct ExportFailure<'a> {
    operation: &'a str,
    status: u16,
    body: &'a [u8],
}
impl<'a> ExportFailure<'a> {
    fn new(operation: &'a str, status: u16, body: &'a [u8]) -> Self {
        Self {
            operation,
            status,
            body,
        }
    }
    fn failure(&self) -> Failure {
        format!(
            "{} failed ({}): {}",
            self.operation,
            self.status,
            String::from_utf8_lossy(self.body)
        )
        .into()
    }
}

/// Retrieves a completed run's manifest and export files through the public API.
pub(crate) struct Export<'a> {
    exchange: &'a dyn Exchange,
    raw: &'a dyn Raw,
    project: &'a Path,
    job_id: &'a str,
    selection: Selection,
    output: &'a Path,
}

impl<'a> Export<'a> {
    pub(crate) fn new(
        exchange: &'a dyn Exchange,
        raw: &'a dyn Raw,
        project: &'a Path,
        job_id: &'a str,
        selection: Selection,
        output: &'a Path,
    ) -> Self {
        Self {
            exchange,
            raw,
            project,
            job_id,
            selection,
            output,
        }
    }
    fn project_id(&self) -> Result<String, Failure> {
        let (status, opened) = self.exchange.exchange(
            "POST",
            "/v1/projects",
            Some(&serde_json::json!({"root":self.project})),
        )?;
        if status != 200 && status != 201 {
            return Err(
                ExportFailure::new("open project", status, opened.to_string().as_bytes()).failure(),
            );
        }
        Ok(opened["id"]
            .as_str()
            .ok_or("project ID missing")?
            .to_owned())
    }
}

/// Writes a completed job's manifest and selected export representations.
pub(crate) trait ExportFiles {
    fn files(&self) -> Result<Vec<PathBuf>, Failure>;
}

impl ExportFiles for Export<'_> {
    fn files(&self) -> Result<Vec<PathBuf>, Failure> {
        let job_id = Uuid::parse_str(self.job_id)?.to_string();
        let project_id = self.project_id()?;
        let base = format!("/v1/projects/{project_id}/jobs/{job_id}");
        let (manifest_status, manifest) = self.raw.raw(&format!("{base}/manifest"))?;
        if manifest_status != 200 {
            return Err(
                ExportFailure::new("manifest export", manifest_status, &manifest).failure(),
            );
        }
        let json = if matches!(self.selection, Selection::Json | Selection::All) {
            let (status, body) = self.raw.raw(&format!("{base}/export"))?;
            if status != 200 {
                return Err(ExportFailure::new("JSON export", status, &body).failure());
            }
            Some(body)
        } else {
            None
        };
        let csv = if matches!(self.selection, Selection::Csv | Selection::All) {
            let (status, body) = self.raw.raw(&format!("{base}/export?format=csv"))?;
            if status != 200 {
                return Err(ExportFailure::new("CSV export", status, &body).failure());
            }
            Some(body)
        } else {
            None
        };
        std::fs::create_dir_all(self.output)?;
        let manifest_path = self.output.join(format!("{job_id}.manifest.json"));
        std::fs::write(&manifest_path, manifest)?;
        let mut files = vec![manifest_path];
        if let Some(json) = json {
            let path = self.output.join(format!("{job_id}.json"));
            std::fs::write(&path, json)?;
            files.push(path);
        }
        if let Some(csv) = csv {
            let path = self.output.join(format!("{job_id}.csv"));
            std::fs::write(&path, csv)?;
            files.push(path);
        }
        Ok(files)
    }
}

impl Execution for Export<'_> {
    fn execute(&self) -> Result<(), Failure> {
        for file in self.files()? {
            println!("{}", file.display());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
