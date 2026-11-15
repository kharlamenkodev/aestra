use crate::workload::{Configuration, Evaluation, Workload};
use crate::{Failure, LocalRecord, Publish};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    configuration: Configuration,
}
pub(crate) trait JobRecords {
    fn submit(&self, project: &str, boot: Uuid, body: Value) -> Result<Value, AdmissionError>;
    fn all(&self, project: &str) -> Result<Vec<Value>, Failure>;
    fn job(&self, project: &str, id: &str) -> Result<Value, Failure>;
}
pub(crate) struct Jobs<'a> {
    directory: &'a Path,
}
impl<'a> Jobs<'a> {
    pub(crate) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
}
impl JobRecords for Jobs<'_> {
    fn submit(&self, project: &str, boot: Uuid, body: Value) -> Result<Value, AdmissionError> {
        let input: Submission =
            serde_json::from_value(body).map_err(AdmissionError::Configuration)?;
        let workload = Workload::new(input.configuration);
        let resolved = workload.resolved()?;
        let now = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|error| AdmissionError::Storage(error.into()))?;
        let id = Uuid::new_v4();
        let job = json!({"id":id,"project_id":project,"submitted_server_id":boot,
            "state":"queued","cancellation_requested":false,"admission_sequence":self.sequence()?,"progress":{"completed_points":0,"total_points":resolved["grid"]["resolved_directions_deg"].as_array().or_else(|| resolved["grid"]["resolved_distances_m"].as_array()).map_or(1, Vec::len)},
            "created_at":now,"configuration":resolved,
            "provenance":workload.provenance()});
        std::fs::create_dir_all(self.directory)
            .map_err(|error| AdmissionError::Storage(error.into()))?;
        LocalRecord::new(
            &self.directory.join(id.to_string()),
            &serde_json::to_vec(&job).map_err(|error| AdmissionError::Storage(error.into()))?,
        )
        .publish()
        .map_err(AdmissionError::Storage)?;
        Ok(job)
    }

    fn all(&self, project: &str) -> Result<Vec<Value>, Failure> {
        let entries = match std::fs::read_dir(self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut jobs = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.path().extension().is_some() {
                continue;
            }
            let name = entry.file_name();
            let id = name.to_str().ok_or("job file name must be UTF-8")?;
            let job = JobSnapshot::new(self.directory, id).observation()?;
            if job["project_id"] == project {
                let created = job["admission_sequence"]
                    .as_u64()
                    .ok_or("job admission sequence missing")?;
                jobs.push((created, job));
            }
        }
        jobs.sort_by_key(|(created, _)| *created);
        Ok(jobs.into_iter().map(|(_, job)| job).collect())
    }

    fn job(&self, project: &str, id: &str) -> Result<Value, Failure> {
        let id = Uuid::parse_str(id)?;
        let job = JobSnapshot::new(self.directory, &id.to_string()).observation()?;
        if job["project_id"] != project {
            return Err("job belongs to a different project".into());
        }
        Ok(job)
    }
}

pub(crate) trait JobLifecycle {
    fn start(&self, id: &str) -> Result<Option<Value>, Failure>;
    fn checkpoint(&self, id: &str, completed: u64) -> Result<bool, Failure>;
    fn cancel(&self, project: &str, id: &str) -> Result<(u16, Value), Failure>;
    fn finish(
        &self,
        id: &str,
        outcome: Result<crate::EvaluationOutcome, crate::EvaluationFailure>,
    ) -> Result<(), Failure>;
}
pub(crate) struct ActiveJobs<'a> {
    directory: &'a Path,
}
impl<'a> ActiveJobs<'a> {
    pub(crate) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
}
pub(crate) trait JobActivity {
    fn busy(&self) -> Result<bool, Failure>;
}
impl JobActivity for ActiveJobs<'_> {
    fn busy(&self) -> Result<bool, Failure> {
        let entries = match std::fs::read_dir(self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        for entry in entries {
            let path = entry?.path();
            if path.extension().is_none() {
                let job: Value = serde_json::from_slice(&std::fs::read(path)?)?;
                if job["state"] == "queued" || job["state"] == "running" {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
impl Jobs<'_> {
    fn sequence(&self) -> Result<u64, AdmissionError> {
        std::fs::create_dir_all(self.directory)
            .map_err(|cause| AdmissionError::Storage(cause.into()))?;
        let mut sequence = 1_u64;
        for entry in std::fs::read_dir(self.directory)
            .map_err(|cause| AdmissionError::Storage(cause.into()))?
        {
            let entry = entry.map_err(|cause| AdmissionError::Storage(cause.into()))?;
            if entry.path().extension().is_none() {
                sequence = sequence
                    .checked_add(1)
                    .ok_or(AdmissionError::Unsupported("admission sequence exhausted"))?;
            }
        }
        Ok(sequence)
    }
}
pub(crate) struct JobState<'a> {
    directory: &'a Path,
}
impl<'a> JobState<'a> {
    pub(crate) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
    fn lock(&self, id: &str) -> Result<std::fs::File, Failure> {
        let path = self
            .directory
            .join(format!("{}.lock", Uuid::parse_str(id)?));
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        lock.lock()?;
        Ok(lock)
    }
    fn read(&self, id: &str) -> Result<Value, Failure> {
        JobSnapshot::new(self.directory, id).read()
    }
    fn publish(&self, id: &str, job: &Value) -> Result<(), Failure> {
        LocalRecord::new(
            &self.directory.join(Uuid::parse_str(id)?.to_string()),
            &serde_json::to_vec(job)?,
        )
        .publish()
    }
}
impl JobLifecycle for JobState<'_> {
    fn start(&self, id: &str) -> Result<Option<Value>, Failure> {
        let _lock = self.lock(id)?;
        let mut job = self.read(id)?;
        if job["state"] != "queued" {
            return Ok(None);
        }
        job["state"] = json!("running");
        job["started_at"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
        self.publish(id, &job)?;
        Ok(Some(job))
    }
    fn checkpoint(&self, id: &str, completed: u64) -> Result<bool, Failure> {
        let _lock = self.lock(id)?;
        let record: CheckpointRecord = serde_json::from_slice(&std::fs::read(
            self.directory.join(Uuid::parse_str(id)?.to_string()),
        )?)?;
        let previous =
            JobSnapshot::new(self.directory, id).completed(record.progress.completed_points)?;
        if completed < previous || completed > record.progress.total_points {
            return Err("invalid evaluator progress".into());
        }
        if completed != previous {
            LocalRecord::new(
                &self.directory.join(format!("{id}.progress")),
                &completed.to_le_bytes(),
            )
            .publish()?;
        }
        Ok(!record.cancellation_requested)
    }

    fn cancel(&self, project: &str, id: &str) -> Result<(u16, Value), Failure> {
        let _lock = self.lock(id)?;
        let mut job = self.read(id)?;
        if job["project_id"] != project {
            return Err("job belongs to a different project".into());
        }
        if job["state"] == "queued" {
            job["cancellation_requested"] = json!(true);
            job["state"] = json!("cancelled");
            job["finished_at"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
            self.publish(id, &job)?;
            return Ok((200, job));
        }
        if job["state"] == "running" {
            job["cancellation_requested"] = json!(true);
            self.publish(id, &job)?;
            return Ok((202, job));
        }
        Ok((200, job))
    }
    fn finish(
        &self,
        id: &str,
        outcome: Result<crate::EvaluationOutcome, crate::EvaluationFailure>,
    ) -> Result<(), Failure> {
        let _lock = self.lock(id)?;
        let mut job = self.read(id)?;
        if job["state"] != "running" {
            return Err("terminal commit requires running job".into());
        }
        if job["cancellation_requested"] == true
            || matches!(&outcome, Ok(crate::EvaluationOutcome::Cancelled))
        {
            job["state"] = json!("cancelled");
        } else {
            match outcome {
                Ok(crate::EvaluationOutcome::Complete(observation)) => {
                    if job["progress"]["completed_points"] != job["progress"]["total_points"] {
                        return Err("evaluator returned incomplete successful progress".into());
                    }
                    job["state"] = json!("succeeded");
                    job["result"] = observation;
                }
                Ok(crate::EvaluationOutcome::Cancelled) => {
                    return Err("unreachable interruption outcome".into());
                }
                Err(error) => {
                    job["state"] = json!("failed");
                    let code = if matches!(&error, crate::EvaluationFailure::Panicked) {
                        "worker_panicked"
                    } else if matches!(&error, crate::EvaluationFailure::Runtime(_)) {
                        "worker_evaluation_failed"
                    } else if let crate::workload::EvaluationFailure::Distance(error) = &error {
                        match error {
                            sls_core::DistanceError::Grid(_) => "invalid_distance_grid",
                            sls_core::DistanceError::Point { index, cause } => {
                                job["error"] =
                                    json!({"index":index,"cause":{"message":cause.to_string()}});
                                "invalid_distance_point"
                            }
                        }
                    } else if job["configuration"]["kind"] == "link.uma-los.evaluate" {
                        match &error {
                            crate::workload::EvaluationFailure::Budget(
                                sls_core::BudgetError::Propagation(
                                    sls_core::LosError::Unsupported(..),
                                ),
                            ) => "unsupported_link_budget_input",
                            crate::workload::EvaluationFailure::Budget(
                                sls_core::BudgetError::ZeroResponse(..),
                            ) => "zero_array_response",
                            crate::workload::EvaluationFailure::Budget(
                                sls_core::BudgetError::UnresolvedResponse(..),
                            ) => "unresolved_array_response",
                            crate::workload::EvaluationFailure::Budget(
                                sls_core::BudgetError::Representation(..),
                            ) => "unrepresentable_link_budget",
                            _ => "invalid_link_budget_input",
                        }
                    } else if job["configuration"]["kind"] == "propagation.uma-los.evaluate" {
                        match &error {
                            crate::workload::EvaluationFailure::Propagation(
                                sls_core::LosError::Unsupported(..),
                            ) => "unsupported_propagation_input",
                            _ => "invalid_propagation_input",
                        }
                    } else if job["configuration"]["kind"] == "antenna.array.sweep" {
                        "invalid_sweep_input"
                    } else if job["configuration"]["kind"] == "antenna.array.evaluate" {
                        "invalid_array_input"
                    } else {
                        "invalid_element_input"
                    };
                    job["error"]["code"] = json!(code);
                    job["error"]["message"] = json!(error.to_string());
                    if let crate::workload::EvaluationFailure::Budget(cause) = &error
                        && let Some(source) = std::error::Error::source(cause)
                    {
                        job["error"]["cause"] = json!({"message":source.to_string()});
                    }
                }
            }
        }
        job["finished_at"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
        self.publish(id, &job)?;
        Ok(())
    }
}

#[derive(Debug)]
pub(crate) enum AdmissionError {
    Configuration(serde_json::Error),
    Unsupported(&'static str),
    Grid(sls_core::GridError),
    Storage(Failure),
}
impl std::fmt::Display for AdmissionError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Configuration(error) => write!(output, "invalid configuration: {error}"),
            Self::Unsupported(message) => output.write_str(message),
            Self::Grid(message) => write!(output, "invalid grid: {message}"),
            Self::Storage(error) => write!(output, "job publication failed: {error}"),
        }
    }
}

#[derive(Deserialize)]
struct CheckpointRecord {
    cancellation_requested: bool,
    progress: PointCount,
}
#[derive(Deserialize)]
struct PointCount {
    completed_points: u64,
    total_points: u64,
}
trait Snapshot {
    fn observation(&self) -> Result<Value, Failure>;
}
struct JobSnapshot<'a> {
    directory: &'a Path,
    id: &'a str,
}
impl<'a> JobSnapshot<'a> {
    fn new(directory: &'a Path, id: &'a str) -> Self {
        Self { directory, id }
    }
    fn completed(&self, fallback: u64) -> Result<u64, Failure> {
        let bytes = match std::fs::read(
            self.directory
                .join(format!("{}.progress", Uuid::parse_str(self.id)?)),
        ) {
            Ok(bytes) => bytes,
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => return Ok(fallback),
            Err(cause) => return Err(cause.into()),
        };
        Ok(u64::from_le_bytes(
            bytes
                .try_into()
                .map_err(|_| "invalid progress record length")?,
        ))
    }
    fn read(&self) -> Result<Value, Failure> {
        let mut job: Value = serde_json::from_slice(&std::fs::read(
            self.directory.join(Uuid::parse_str(self.id)?.to_string()),
        )?)?;
        if job["state"] == "running" {
            job["progress"]["completed_points"] = json!(
                self.completed(
                    job["progress"]["completed_points"]
                        .as_u64()
                        .ok_or("progress missing")?
                )?
            );
        }
        Ok(job)
    }
}
impl Snapshot for JobSnapshot<'_> {
    fn observation(&self) -> Result<Value, Failure> {
        let _lock = JobState::new(self.directory).lock(self.id)?;
        self.read()
    }
}

#[cfg(test)]
mod tests;
