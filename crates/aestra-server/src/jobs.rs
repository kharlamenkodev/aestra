use crate::archive::AdmissionOrder;
use crate::record_schema::ObservationSchemas;
use crate::run_record::StoredRun;
use crate::scenario::ScenarioAdmission;
use crate::workload::{JobErrorContext, NonfiniteValue, ScenarioContextReport, budget_code};
use crate::{Failure, LocalRecord, Publish, RunValidity};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

pub(crate) trait JobRecords {
    /// Admit one catalog-resolved scenario atomically: the configuration and
    /// provenance come from the parsed scenario, the tick and UE counts are
    /// known, and the job is recorded queued. The inputs are server-resolved,
    /// so the only failure mode is storage.
    fn submit_scenario(
        &self,
        project: &str,
        boot: Uuid,
        scenario: ScenarioAdmission,
        order: &dyn AdmissionOrder,
    ) -> Result<Value, Failure>;
    fn all(&self, project: &str) -> Result<Vec<Value>, Failure>;
    fn job(&self, project: &str, id: &str) -> Result<Value, JobReadError>;
}
pub(crate) struct Jobs<'a> {
    directory: &'a Path,
    schema: &'a ObservationSchemas,
}
impl<'a> Jobs<'a> {
    pub(crate) fn new(directory: &'a Path, schema: &'a ObservationSchemas) -> Self {
        Self { directory, schema }
    }
}
impl JobRecords for Jobs<'_> {
    fn submit_scenario(
        &self,
        project: &str,
        boot: Uuid,
        scenario: ScenarioAdmission,
        order: &dyn AdmissionOrder,
    ) -> Result<Value, Failure> {
        let sequence = order.sequence()?;
        let now = OffsetDateTime::now_utc().format(&Rfc3339)?;
        let id = Uuid::new_v4();
        let mut configuration = scenario.configuration;
        configuration["tick_count"] = json!(scenario.tick_count);
        configuration["ue_count"] = json!(scenario.ue_count);
        let job = json!({"id":id,"project_id":project,"submitted_server_id":boot,
            "record_version":1,"state":"queued","cancellation_requested":false,"admission_sequence":sequence,"progress":{"completed_points":0,"total_points":scenario.tick_count},
            "created_at":now,"configuration":configuration,"provenance":scenario.provenance,
            "scenario_id":scenario.scenario_id,"scenario_label":scenario.scenario_label});
        std::fs::create_dir_all(self.directory)?;
        LocalRecord::new(
            &self.directory.join(id.to_string()),
            &serde_json::to_vec(&job)?,
        )
        .publish()?;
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
            if let Some(extension) = entry.path().extension() {
                // A legacy `.result` store is tolerated so reopening a project
                // written before the CSV result stays non-breaking; terminal
                // cleanup discards it together with the job record.
                if ["pending", "lock", "progress", "ticks", "csv", "result"]
                    .iter()
                    .any(|known| extension == *known)
                {
                    Uuid::parse_str(
                        entry
                            .path()
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .ok_or("invalid job artifact name")?,
                    )?;
                    continue;
                }
                return Err("unknown file in project job store".into());
            }
            let name = entry.file_name();
            let id = name.to_str().ok_or("job file name must be UTF-8")?;
            let job = JobSnapshot::new(self.directory, id, self.schema).listed()?;
            if job["project_id"] != project {
                return Err("project store contains a foreign job record".into());
            }
            let sequence = job["admission_sequence"]
                .as_u64()
                .ok_or("job admission sequence missing")?;
            jobs.push((sequence, job));
        }
        let mut boots = std::collections::BTreeMap::new();
        for (_, job) in &jobs {
            let boot = job["submitted_server_id"]
                .as_str()
                .ok_or("boot ID missing")?;
            let created = OffsetDateTime::parse(
                job["created_at"]
                    .as_str()
                    .ok_or("creation timestamp missing")?,
                &Rfc3339,
            )?;
            boots
                .entry(boot.to_owned())
                .and_modify(|first: &mut OffsetDateTime| {
                    if created < *first {
                        *first = created;
                    }
                })
                .or_insert(created);
        }
        let mut ordered = Vec::new();
        for (sequence, job) in jobs {
            let boot = job["submitted_server_id"]
                .as_str()
                .ok_or("boot ID missing")?;
            let first = boots.get(boot).ok_or("boot ordering missing")?;
            let id = job["id"].as_str().ok_or("job ID missing")?;
            ordered.push(((*first, boot.to_owned(), sequence, id.to_owned()), job));
        }
        ordered.sort_by(|(left, _), (right, _)| left.cmp(right));
        Ok(ordered.into_iter().map(|(_, job)| job).collect())
    }

    fn job(&self, project: &str, id: &str) -> Result<Value, JobReadError> {
        let id = Uuid::parse_str(id).map_err(|_| JobReadError::Missing)?;
        match std::fs::metadata(self.directory.join(id.to_string())) {
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => {
                return Err(JobReadError::Missing);
            }
            Err(cause) => return Err(JobReadError::Invalid(cause.into())),
            Ok(_) => {}
        }
        let job = JobSnapshot::new(self.directory, &id.to_string(), self.schema)
            .observation()
            .map_err(JobReadError::Invalid)?;
        if job["project_id"] != project {
            return Err(JobReadError::Missing);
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
                let job: ActivityRecord = serde_json::from_slice(&std::fs::read(path)?)?;
                if job.state == "queued" || job.state == "running" {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
/// Recording of job activity for the busy check.
pub(crate) struct JobState<'a> {
    directory: &'a Path,
    schema: &'a ObservationSchemas,
}
impl<'a> JobState<'a> {
    pub(crate) fn new(directory: &'a Path, schema: &'a ObservationSchemas) -> Self {
        Self { directory, schema }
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
        JobSnapshot::new(self.directory, id, self.schema).read(true)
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
        let previous = JobSnapshot::new(self.directory, id, self.schema)
            .completed(record.progress.completed_points)?;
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
                    // Only timeline scenario jobs reach this worker commit; their
                    // evaluation fails through the accepted link budget or the
                    // generic runtime, frame and result-store faults.
                    let code = if matches!(&error, crate::EvaluationFailure::Panicked) {
                        "worker_panicked"
                    } else if matches!(
                        &error,
                        crate::EvaluationFailure::Runtime(_)
                            | crate::EvaluationFailure::Frames(_)
                            | crate::EvaluationFailure::ResultStore(_)
                    ) {
                        "worker_evaluation_failed"
                    } else {
                        match &error {
                            crate::workload::EvaluationFailure::Budget(cause) => budget_code(cause),
                            crate::workload::EvaluationFailure::Scenario(scenario) => {
                                scenario.category()
                            }
                            _ => "invalid_link_budget_input",
                        }
                    };
                    job["error"]["code"] = json!(code);
                    job["error"]["message"] = json!(error.to_string());
                    match &error {
                        crate::workload::EvaluationFailure::Budget(cause) => {
                            if let Some(source) = std::error::Error::source(cause) {
                                job["error"]["cause"] = json!({"message":source.to_string()});
                            }
                        }
                        crate::workload::EvaluationFailure::Scenario(scenario) => {
                            job["error"]["context"] = JobErrorContext.observation(scenario);
                            let mut cause: &dyn std::error::Error = scenario;
                            while let Some(source) = cause.source() {
                                cause = source;
                            }
                            job["error"]["cause"] = json!({"message":cause.to_string()});
                        }
                        _ => {}
                    }
                }
            }
        }
        job["finished_at"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
        self.publish(id, &job)?;
        if job["configuration"]["kind"] == "link.uma-los.timeline" && job["state"] != "succeeded" {
            // The terminal record is committed first; a partial CSV must never
            // become output, so a cleanup fault propagates as an operational
            // failure instead of being silently ignored.
            crate::result_writer::discard(
                &self.directory.join(format!("{}.csv", Uuid::parse_str(id)?)),
            )?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(crate) enum AdmissionError {
    Configuration(serde_json::Error),
    Unsupported(&'static str),
    Grid(aestra_core::GridError),
    Nonfinite(NonfiniteValue),
    Storage(Failure),
    Curves(Failure),
}
impl std::fmt::Display for AdmissionError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Configuration(error) => write!(output, "invalid configuration: {error}"),
            Self::Unsupported(message) => output.write_str(message),
            Self::Grid(message) => write!(output, "invalid grid: {message}"),
            Self::Nonfinite(violation) => std::fmt::Display::fmt(violation, output),
            Self::Storage(error) => write!(output, "job publication failed: {error}"),
            Self::Curves(error) => write!(output, "BLER curve data unavailable: {error}"),
        }
    }
}

#[derive(Deserialize)]
struct ActivityRecord {
    state: String,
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
    /// The listing view: same contract without streaming job-owned stores.
    fn listed(&self) -> Result<Value, Failure>;
}
struct JobSnapshot<'a> {
    directory: &'a Path,
    id: &'a str,
    schema: &'a ObservationSchemas,
}
impl<'a> JobSnapshot<'a> {
    fn new(directory: &'a Path, id: &'a str, schema: &'a ObservationSchemas) -> Self {
        Self {
            directory,
            id,
            schema,
        }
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
    fn read(&self, thorough: bool) -> Result<Value, Failure> {
        let bytes = std::fs::read(self.directory.join(Uuid::parse_str(self.id)?.to_string()))?;
        let stored = StoredRun::new(&bytes, self.schema, Some(self.directory));
        let mut job = if thorough {
            stored
                .validated()
                .map_err(|cause| -> Failure { Box::new(cause) })?
        } else {
            stored.listed()?
        };
        if job["id"] != self.id {
            return Err("job record ID differs from filename".into());
        }
        if job["state"] == "running" {
            job["progress"]["completed_points"] = json!(
                self.completed(
                    job["progress"]["completed_points"]
                        .as_u64()
                        .ok_or("progress missing")?
                )?
            );
        }
        if job["progress"]["completed_points"].as_u64() > job["progress"]["total_points"].as_u64() {
            return Err("persisted progress exceeds total".into());
        }
        Ok(job)
    }
}
impl Snapshot for JobSnapshot<'_> {
    fn observation(&self) -> Result<Value, Failure> {
        let _lock = JobState::new(self.directory, self.schema).lock(self.id)?;
        self.read(true)
    }
    fn listed(&self) -> Result<Value, Failure> {
        let _lock = JobState::new(self.directory, self.schema).lock(self.id)?;
        self.read(false)
    }
}

#[cfg(test)]
mod tests;

/// Recovery of a project while its exclusive store lease is held.
pub(crate) trait JobRecovery {
    fn recover(&self, project: &str, boot: Uuid) -> Result<(), Failure>;
}
impl JobRecovery for Jobs<'_> {
    fn recover(&self, project: &str, boot: Uuid) -> Result<(), Failure> {
        let jobs = self.all(project)?;
        for job in jobs {
            if job["submitted_server_id"] == boot.to_string() {
                return Err("unregistered project contains a job from this boot".into());
            }
            if job["state"] == "queued" || job["state"] == "running" {
                let id = job["id"].as_str().ok_or("job ID missing")?;
                let state = JobState::new(self.directory, self.schema);
                let _lock = state.lock(id)?;
                let mut interrupted = state.read(id)?;
                let now = OffsetDateTime::now_utc().format(&Rfc3339)?;
                interrupted["state"] = json!("failed");
                interrupted["error"] = json!({"code":"server_interrupted","message":"The submitting server stopped before terminal publication; computation was not resumed"});
                interrupted["finished_at"] = json!(now);
                interrupted["recovered_at"] = json!(now);
                state.publish(id, &interrupted)?;
                if interrupted["configuration"]["kind"] == "link.uma-los.timeline" {
                    // An interrupted run may have written partial rows; the record is
                    // terminal without a result, so a cleanup fault propagates as an
                    // operational failure instead of being silently ignored.
                    crate::result_writer::discard(&self.directory.join(format!("{id}.csv")))?;
                }
            }
        }
        Ok(())
    }
}

impl std::error::Error for AdmissionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Configuration(cause) => Some(cause),
            Self::Grid(cause) => Some(cause),
            Self::Nonfinite(cause) => Some(cause),
            Self::Storage(cause) => Some(cause.as_ref()),
            Self::Curves(cause) => Some(cause.as_ref()),
            Self::Unsupported(_) => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum JobReadError {
    Missing,
    Invalid(Failure),
}
impl std::fmt::Display for JobReadError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => output.write_str("job not found in selected project"),
            Self::Invalid(cause) => write!(output, "invalid persisted run: {cause}"),
        }
    }
}
impl std::error::Error for JobReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Missing => None,
            Self::Invalid(cause) => Some(cause.as_ref()),
        }
    }
}
