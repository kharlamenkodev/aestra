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
    fn complete(&self, id: &str) -> Result<(), Failure>;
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
            "state":"running","progress":{"completed_points":0,"total_points":resolved["grid"]["resolved_directions_deg"].as_array().or_else(|| resolved["grid"]["resolved_distances_m"].as_array()).map_or(1, Vec::len)},
            "created_at":now,"started_at":now,"configuration":resolved,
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
            let job: Value = serde_json::from_slice(&std::fs::read(entry.path())?)?;
            if job["project_id"] == project {
                let created = OffsetDateTime::parse(
                    job["created_at"].as_str().ok_or("job timestamp missing")?,
                    &Rfc3339,
                )?;
                jobs.push((created, job));
            }
        }
        jobs.sort_by_key(|(created, _)| *created);
        Ok(jobs.into_iter().map(|(_, job)| job).collect())
    }

    fn job(&self, project: &str, id: &str) -> Result<Value, Failure> {
        let id = Uuid::parse_str(id)?;
        let job: Value =
            serde_json::from_slice(&std::fs::read(self.directory.join(id.to_string()))?)?;
        if job["project_id"] != project {
            return Err("job belongs to a different project".into());
        }
        Ok(job)
    }

    fn complete(&self, id: &str) -> Result<(), Failure> {
        let path = self.directory.join(Uuid::parse_str(id)?.to_string());
        let mut job: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        let config: Configuration = serde_json::from_value(job["configuration"].clone())?;
        match Workload::new(config).observation() {
            Ok(observation) => {
                job["state"] = json!("succeeded");
                job["progress"]["completed_points"] = job["progress"]["total_points"].clone();
                job["result"] = observation;
            }
            Err(error) => {
                job["state"] = json!("failed");
                let code = if let crate::workload::EvaluationFailure::Distance(error) = &error {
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
                            sls_core::BudgetError::Propagation(sls_core::LosError::Unsupported(..)),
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
        job["finished_at"] = json!(OffsetDateTime::now_utc().format(&Rfc3339)?);
        LocalRecord::new(&path, &serde_json::to_vec(&job)?).publish()?;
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
