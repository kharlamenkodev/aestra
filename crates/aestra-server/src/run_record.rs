use crate::Failure;
use crate::record_schema::{ObservationSchemas, ObservationValidity};
use crate::workload::{Configuration, Evaluation, ObservationLayout, Workload};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

/// Validation of a complete versioned persisted run, without evaluating its scientific inputs.
pub trait RunValidity {
    /// Decode a schema-1 record and reject inconsistent snapshots or incomplete terminal results.
    fn validated(&self) -> Result<Value, RunRecordError>;
}
/// Serialized run bytes at the project storage boundary.
///
/// This bytes-only boundary validates structure, schema and provenance, but it cannot verify
/// job-owned store consistency (such as a timeline result store), because it has no project
/// job directory. The server-side `StoredRun` validation binds the directory and applies the
/// full consistency contract.
pub struct RunRecord<'a> {
    bytes: &'a [u8],
}
impl<'a> RunRecord<'a> {
    /// Bind bytes without parsing or applying defaults.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}
impl RunValidity for RunRecord<'_> {
    fn validated(&self) -> Result<Value, RunRecordError> {
        let schema = serde_json::from_str(include_str!(
            "../../../docs/api/persisted-observations-v1.json"
        ))
        .map_err(|cause| RunRecordError::new(Box::new(cause)))?;
        StoredRun::new(self.bytes, &schema, None).validated()
    }
}

trait ScientificIdentity {
    fn identity(&self) -> Result<Value, Failure>;
}

/// Scientific metadata for compatibility checks, with historical engine identities preserved
/// in the stored record rather than compared to the current executable's version.
struct ScientificProvenance<'a> {
    value: &'a Value,
}

impl<'a> ScientificProvenance<'a> {
    fn new(value: &'a Value) -> Self {
        Self { value }
    }
}

impl ScientificIdentity for ScientificProvenance<'_> {
    fn identity(&self) -> Result<Value, Failure> {
        let mut identity = self.value.clone();
        let object = identity
            .as_object_mut()
            .ok_or("invalid persisted provenance")?;
        if object
            .remove("engine_version")
            .as_ref()
            .is_none_or(|value| value.as_str().is_none_or(str::is_empty))
        {
            return Err("invalid or incompatible persisted scientific provenance".into());
        }
        if let Some(antenna) = object.get_mut("antenna") {
            *antenna = ScientificProvenance::new(antenna).identity()?;
        }
        Ok(identity)
    }
}

pub(crate) struct StoredRun<'a> {
    bytes: &'a [u8],
    schema: &'a ObservationSchemas,
    directory: Option<&'a Path>,
}
impl<'a> StoredRun<'a> {
    pub(crate) fn new(
        bytes: &'a [u8],
        schema: &'a ObservationSchemas,
        directory: Option<&'a Path>,
    ) -> Self {
        Self {
            bytes,
            schema,
            directory,
        }
    }
}
impl RunValidity for StoredRun<'_> {
    fn validated(&self) -> Result<Value, RunRecordError> {
        self.decode(true).map_err(RunRecordError::new)
    }
}
impl StoredRun<'_> {
    /// Validate for a job listing: structure, summary and store existence only,
    /// without streaming every stored row.
    pub(crate) fn listed(&self) -> Result<Value, Failure> {
        self.decode(false)
    }
    fn decode(&self, thorough: bool) -> Result<Value, Failure> {
        let record: Record = serde_json::from_slice(self.bytes)?;
        if record.record_version != 1 {
            return Err("unsupported run record_version; supported: 1".into());
        }
        Uuid::parse_str(&record.project_id)?;
        let timeline = record.configuration["kind"] == "link.uma-los.timeline";
        if record.admission_sequence == 0
            || (record.progress.total_points == 0 && !timeline)
            || record.progress.completed_points > record.progress.total_points
        {
            return Err("invalid persisted admission sequence or progress".into());
        }
        OffsetDateTime::parse(&record.created_at, &Rfc3339)?;
        for timestamp in [
            &record.started_at,
            &record.finished_at,
            &record.recovered_at,
        ]
        .into_iter()
        .flatten()
        {
            OffsetDateTime::parse(timestamp, &Rfc3339)?;
        }
        let mut admitted = record.configuration.clone();
        let (tick_count, ue_count) = if timeline {
            let object = admitted
                .as_object_mut()
                .ok_or("persisted configuration must be an object")?;
            (object.remove("tick_count"), object.remove("ue_count"))
        } else {
            (None, None)
        };
        let input = Configuration::deserialize(&admitted)?;
        let workload = Workload::new(input);
        let resolved = workload.resolved()?;
        if resolved != admitted {
            return Err("persisted configuration must contain complete resolved inputs".into());
        }
        if timeline {
            if tick_count
                .as_ref()
                .and_then(Value::as_u64)
                .is_none_or(|count| count == 0)
            {
                return Err("invalid persisted tick_count".into());
            }
            let ue_count = ue_count
                .as_ref()
                .and_then(Value::as_u64)
                .filter(|count| *count > 0)
                .ok_or("invalid persisted ue_count")?;
            let roster = record.configuration["nodes"]
                .as_object()
                .ok_or("persisted timeline has no node roster")?
                .keys()
                .filter(|name| *name != "gnb")
                .count();
            if u64::try_from(roster)? != ue_count {
                return Err("persisted ue_count differs from the node roster".into());
            }
        }
        let expected = ScientificProvenance::new(&workload.provenance()?).identity()?;
        let provenance = ScientificProvenance::new(&record.provenance).identity()?;
        if provenance != expected {
            return Err("invalid or incompatible persisted scientific provenance".into());
        }
        let total = if timeline {
            match tick_count {
                None => 0,
                Some(count) => count.as_u64().ok_or("invalid persisted tick_count")?,
            }
        } else {
            u64::try_from(
                record.configuration["grid"]["resolved_directions_deg"]
                    .as_array()
                    .or_else(|| record.configuration["grid"]["resolved_distances_m"].as_array())
                    .map_or(1, Vec::len),
            )?
        };
        if record.progress.total_points != total {
            return Err("persisted progress total differs from snapshot".into());
        }
        let terminal = ["succeeded", "failed", "cancelled"].contains(&record.state.as_str());
        if terminal != record.finished_at.is_some()
            || (record.state == "queued" && record.started_at.is_some())
            || (record.state == "running" && record.started_at.is_none())
            || (record.state == "succeeded" && record.started_at.is_none())
        {
            return Err("inconsistent persisted lifecycle timestamps".into());
        }
        match record.state.as_str() {
            "succeeded" => {
                if record.progress.completed_points != record.progress.total_points
                    || record.error.is_some()
                    || record.cancellation_requested
                {
                    return Err("inconsistent persisted successful outcome".into());
                }
                StoredResult::new(
                    &record.configuration,
                    &record.provenance,
                    record
                        .result
                        .as_ref()
                        .ok_or("successful record is missing its result")?,
                    self.schema,
                    self.directory,
                    &record.id,
                )
                .validate(thorough)?;
            }
            "failed" => {
                let error = record
                    .error
                    .as_ref()
                    .ok_or("failed record is missing its cause")?;
                self.schema.validate("JobError", error)?;
                if error["code"].as_str().is_none_or(str::is_empty)
                    || error["message"].as_str().is_none_or(str::is_empty)
                    || error
                        .get("cause")
                        .is_some_and(|cause| cause["message"].as_str().is_none_or(str::is_empty))
                    || (error["code"] == "invalid_distance_point"
                        && (error["index"].as_u64().is_none() || error.get("cause").is_none()))
                {
                    return Err("invalid persisted failure cause".into());
                }
                if let Some(context) = error.get("context") {
                    let has_tick = context.get("tick").is_some();
                    let has_time = context.get("t_s").is_some();
                    let has_ue = context.get("ue_id").is_some();
                    let has_direction = context.get("direction").is_some();
                    if has_tick || has_time || has_ue || has_direction {
                        // A link context carries its tick, time, UE identity
                        // and direction together; a configuration context must
                        // not invent any of them.
                        if !(has_tick && has_time && has_ue && has_direction) {
                            return Err("incomplete persisted link failure context".into());
                        }
                        let time = context["t_s"]
                            .as_f64()
                            .ok_or("invalid persisted link failure context")?;
                        if !time.is_finite() || time < 0.0 {
                            return Err("invalid persisted link failure time".into());
                        }
                    }
                }
            }
            "queued" | "running" | "cancelled" => {
                if record.error.is_some() {
                    return Err("nonfailed record contains a failure cause".into());
                }
            }
            _ => return Err("unknown persisted job state".into()),
        }
        if record.state != "succeeded" && record.result.is_some() {
            return Err("unfinished or unsuccessful record contains a scientific result".into());
        }
        let interrupted = record
            .error
            .as_ref()
            .is_some_and(|error| error["code"] == "server_interrupted");
        if interrupted != record.recovered_at.is_some()
            || (record.recovered_at.is_some()
                && (record.state != "failed" || record.recovered_at != record.finished_at))
        {
            return Err("invalid persisted recovery cause".into());
        }
        Ok(record.representation())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    record_version: u32,
    id: Uuid,
    project_id: String,
    submitted_server_id: Uuid,
    admission_sequence: u64,
    state: String,
    cancellation_requested: bool,
    progress: Progress,
    created_at: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    recovered_at: Option<String>,
    configuration: Value,
    provenance: Value,
    result: Option<Value>,
    error: Option<Value>,
    scenario_id: Option<String>,
    scenario_label: Option<String>,
}
impl Record {
    fn representation(self) -> Value {
        let mut object = serde_json::Map::from_iter([
            ("record_version".into(), self.record_version.into()),
            ("id".into(), self.id.to_string().into()),
            ("project_id".into(), self.project_id.into()),
            (
                "submitted_server_id".into(),
                self.submitted_server_id.to_string().into(),
            ),
            ("admission_sequence".into(), self.admission_sequence.into()),
            ("state".into(), self.state.into()),
            (
                "cancellation_requested".into(),
                self.cancellation_requested.into(),
            ),
            (
                "progress".into(),
                Value::Object(serde_json::Map::from_iter([
                    (
                        "completed_points".into(),
                        self.progress.completed_points.into(),
                    ),
                    ("total_points".into(), self.progress.total_points.into()),
                ])),
            ),
            ("created_at".into(), self.created_at.into()),
            ("configuration".into(), self.configuration),
            ("provenance".into(), self.provenance),
        ]);
        for (name, timestamp) in [
            ("started_at", self.started_at),
            ("finished_at", self.finished_at),
            ("recovered_at", self.recovered_at),
        ] {
            if let Some(timestamp) = timestamp {
                object.insert(name.into(), timestamp.into());
            }
        }
        for (name, value) in [("result", self.result), ("error", self.error)] {
            if let Some(value) = value {
                object.insert(name.into(), value);
            }
        }
        for (name, value) in [
            ("scenario_id", self.scenario_id),
            ("scenario_label", self.scenario_label),
        ] {
            if let Some(value) = value {
                object.insert(name.into(), value.into());
            }
        }
        Value::Object(object)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Progress {
    completed_points: u64,
    total_points: u64,
}
struct StoredResult<'a> {
    configuration: &'a Value,
    provenance: &'a Value,
    result: &'a Value,
    schema: &'a ObservationSchemas,
    directory: Option<&'a Path>,
    id: &'a Uuid,
}
impl<'a> StoredResult<'a> {
    fn new(
        configuration: &'a Value,
        provenance: &'a Value,
        result: &'a Value,
        schema: &'a ObservationSchemas,
        directory: Option<&'a Path>,
        id: &'a Uuid,
    ) -> Self {
        Self {
            configuration,
            provenance,
            result,
            schema,
            directory,
            id,
        }
    }
    /// Validate one persisted result. Thorough validation additionally reads the
    /// timeline result CSV, checking readability, the checked observation-count
    /// summary and the complete ordered `(tick, ue_id, direction)` identity sequence;
    /// listing validation checks the summary and CSV existence.
    fn validate(&self, thorough: bool) -> Result<(), Failure> {
        let kind = self.configuration["kind"]
            .as_str()
            .ok_or("missing workload kind")?;
        let name = match kind {
            "antenna.element.evaluate" => "ElementObservation",
            "antenna.endpoints.evaluate" => "EndpointObservation",
            "antenna.array.evaluate" => "ArrayObservation",
            "antenna.array.sweep" => "SweepObservation",
            "propagation.uma-los.evaluate" => "LosObservation",
            "link.uma-los.evaluate" => "BudgetObservation",
            "link.uma-los.sweep" => "DistanceObservation",
            "link.uma-los.timeline" => "TimelineObservation",
            _ => return Err("unsupported persisted result workload".into()),
        };
        self.schema.validate(name, self.result)?;
        if kind == "link.uma-los.timeline" {
            let summary = self.result["rows"]
                .as_u64()
                .ok_or("persisted timeline result has no row count")?;
            let ticks = self.configuration["tick_count"]
                .as_u64()
                .ok_or("persisted timeline has no tick_count")?;
            let ue_count = self.configuration["ue_count"]
                .as_u64()
                .ok_or("persisted timeline has no ue_count")?;
            // The result summary is the number of directional link observations:
            // the tick count times the UE count times the two link directions.
            let expected = ticks
                .checked_mul(ue_count)
                .and_then(|pairs| pairs.checked_mul(2))
                .ok_or("persisted timeline counts overflow")?;
            if summary != expected {
                return Err("persisted result row count differs from snapshot".into());
            }
            if let Some(directory) = self.directory {
                let path = directory.join(format!("{}.csv", self.id));
                if !thorough && !path.is_file() {
                    return Err("stored timeline result CSV is missing".into());
                }
                if thorough {
                    let csv = crate::result_writer::read(&path)?;
                    if csv.provenance != *self.provenance {
                        return Err(
                            "stored result provenance differs from the persisted snapshot".into(),
                        );
                    }
                    if csv.configuration != *self.configuration {
                        return Err(
                            "stored result configuration differs from the persisted snapshot"
                                .into(),
                        );
                    }
                    let layout: Vec<String> = crate::workload::TimelineLayout::new()
                        .columns()
                        .iter()
                        .map(|column| column.label())
                        .collect();
                    if csv.header != layout {
                        return Err(
                            "stored result header is not the current timeline header".into()
                        );
                    }
                    if csv.rows.len() as u64 != summary {
                        return Err(
                            "stored result row count differs from the persisted summary".into()
                        );
                    }
                    // Row ordinal r describes pair p = r / 2 (tick p / M, UE
                    // ids[p % M]) and direction r % 2 (downlink then uplink):
                    // every (tick, ue_id, direction) observation exactly once,
                    // in tick-major, lexicographic-UE, downlink-first order.
                    let mut ids: Vec<&str> = self.configuration["nodes"]
                        .as_object()
                        .ok_or("persisted timeline has no node roster")?
                        .keys()
                        .map(String::as_str)
                        .filter(|name| *name != "gnb")
                        .collect();
                    ids.sort_unstable();
                    let width = layout.len();
                    for (ordinal, row) in csv.rows.iter().enumerate() {
                        let ordinal = u64::try_from(ordinal)?;
                        if row.len() != width {
                            return Err(
                                "stored result row width differs from the timeline header".into()
                            );
                        }
                        let pair = ordinal / 2;
                        let ue = usize::try_from(pair % ue_count)?;
                        if row.first().and_then(|cell| cell.parse::<u64>().ok())
                            != Some(pair / ue_count)
                        {
                            return Err("stored result row tick mismatch".into());
                        }
                        if row.get(2).map(String::as_str) != ids.get(ue).copied() {
                            return Err("stored result row ue_id mismatch".into());
                        }
                        let expected_direction = if ordinal.is_multiple_of(2) {
                            "downlink"
                        } else {
                            "uplink"
                        };
                        if row.get(3).map(String::as_str) != Some(expected_direction) {
                            return Err("stored result row direction mismatch".into());
                        }
                    }
                }
            }
        }
        if kind.ends_with(".sweep") {
            let rows = self.result["rows"]
                .as_array()
                .ok_or("persisted sweep result has no rows")?;
            let grid = if kind == "antenna.array.sweep" {
                "resolved_directions_deg"
            } else {
                "resolved_distances_m"
            };
            let samples = self.configuration["grid"][grid]
                .as_array()
                .ok_or("persisted sweep has no resolved samples")?;
            if rows.len() != samples.len() {
                return Err("persisted result row count differs from snapshot".into());
            }
            for (index, row) in rows.iter().enumerate() {
                if row["index"].as_u64() != Some(u64::try_from(index)?) {
                    return Err("persisted result row index mismatch".into());
                }
            }
        }
        Ok(())
    }
}

/// Invalid persisted data, retaining the original parser, schema or numerical-input cause.
#[derive(Debug)]
pub struct RunRecordError {
    cause: Failure,
}
impl RunRecordError {
    fn new(cause: Failure) -> Self {
        Self { cause }
    }
}
impl std::fmt::Display for RunRecordError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "invalid run record: {}", self.cause)
    }
}
impl std::error::Error for RunRecordError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}
