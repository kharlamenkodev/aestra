use crate::{Failure, LocalRecord, Publish};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sls_core::{Element, Parameters, Response};
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    configuration: Configuration,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    schema_version: u32,
    kind: String,
    model: Model,
    direction: Direction,
    element_parameters: Option<ElementParameters>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Model {
    id: String,
    revision: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Direction {
    zenith_deg: f64,
    azimuth_deg: f64,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ElementParameters {
    horizontal_3db_beamwidth_deg: f64,
    vertical_3db_beamwidth_deg: f64,
    peak_gain_dbi: f64,
    maximum_attenuation_db: f64,
    vertical_sidelobe_attenuation_db: f64,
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
        let config = input.configuration;
        if config.schema_version != 1 || config.kind != "antenna.element.evaluate" {
            return Err(AdmissionError::Unsupported(
                "supported workload: schema_version 1, antenna.element.evaluate only",
            ));
        }
        if config.model.id != "3gpp-element"
            || config
                .model
                .revision
                .as_deref()
                .is_some_and(|revision| revision != "tr38901-19.1.0-v1")
        {
            return Err(AdmissionError::Unsupported(
                "supported model: 3gpp-element revision tr38901-19.1.0-v1",
            ));
        }
        let resolved = Configuration {
            model: Model {
                id: config.model.id,
                revision: Some("tr38901-19.1.0-v1".into()),
            },
            element_parameters: Some(config.element_parameters.unwrap_or(ElementParameters {
                horizontal_3db_beamwidth_deg: 65.0,
                vertical_3db_beamwidth_deg: 65.0,
                peak_gain_dbi: 8.0,
                maximum_attenuation_db: 30.0,
                vertical_sidelobe_attenuation_db: 30.0,
            })),
            ..config
        };
        let now = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|error| AdmissionError::Storage(error.into()))?;
        let id = Uuid::new_v4();
        let job = json!({"id":id,"project_id":project,"submitted_server_id":boot,
            "state":"running","progress":{"completed_points":0,"total_points":1},
            "created_at":now,"started_at":now,"configuration":resolved,
            "provenance":{"engine_version":env!("CARGO_PKG_VERSION"),
                "model_id":"3gpp-element","model_revision":"tr38901-19.1.0-v1",
                "references":[{"document":"3GPP TR 38.901","version":"19.1.0","release":19,
                    "clauses":["7.1","7.3.0 Table 7.3-1"],"role":"baseline"}]}});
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
        let p = config
            .element_parameters
            .ok_or("resolved parameters missing")?;
        match Element::new(
            config.direction.zenith_deg,
            config.direction.azimuth_deg,
            Parameters::new(
                p.horizontal_3db_beamwidth_deg,
                p.vertical_3db_beamwidth_deg,
                p.peak_gain_dbi,
                p.maximum_attenuation_db,
                p.vertical_sidelobe_attenuation_db,
            ),
        )
        .gain_dbi()
        {
            Ok(gain) => {
                job["state"] = json!("succeeded");
                job["progress"]["completed_points"] = json!(1);
                job["result"] = json!({"gain_dbi":gain,"zenith_deg":config.direction.zenith_deg,
                        "azimuth_deg":config.direction.azimuth_deg});
            }
            Err(error) => {
                job["state"] = json!("failed");
                job["error"] = json!({"code":"invalid_element_input","message":error.to_string()});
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
    Storage(Failure),
}
impl std::fmt::Display for AdmissionError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Configuration(error) => write!(output, "invalid configuration: {error}"),
            Self::Unsupported(message) => output.write_str(message),
            Self::Storage(error) => write!(output, "job publication failed: {error}"),
        }
    }
}
