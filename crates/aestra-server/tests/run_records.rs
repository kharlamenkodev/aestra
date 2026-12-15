//! Public persisted-record validity, independently authored schema-1 scalar record.
use aestra_server::{Failure, RunRecord, RunValidity};
use serde_json::{Value, json};
use std::error::Error;

struct DamagedRecord<'a> {
    pointer: &'a str,
    replacement: Value,
}
impl<'a> DamagedRecord<'a> {
    fn new(pointer: &'a str, replacement: Value) -> Self {
        Self {
            pointer,
            replacement,
        }
    }
}
trait Rejection {
    fn reason(&self) -> Result<String, Failure>;
}
impl Rejection for DamagedRecord<'_> {
    fn reason(&self) -> Result<String, Failure> {
        let mut record: Value =
            serde_json::from_str(include_str!("fixtures/persisted-element.json"))?;
        *record
            .pointer_mut(self.pointer)
            .ok_or("fixture mutation path missing")? = self.replacement.clone();
        match RunRecord::new(&serde_json::to_vec(&record)?).validated() {
            Ok(record) => Ok(format!("unexpectedly accepted: {record}")),
            Err(cause) => Ok(cause.source().ok_or("missing validity cause")?.to_string()),
        }
    }
}

struct EditedRecord<'a> {
    bytes: &'a [u8],
    pointer: &'a str,
    replacement: Value,
}

impl<'a> EditedRecord<'a> {
    fn new(bytes: &'a [u8], pointer: &'a str, replacement: Value) -> Self {
        Self {
            bytes,
            pointer,
            replacement,
        }
    }
}

trait RecordObservation {
    fn record(&self) -> Result<Value, Failure>;
}

impl RecordObservation for EditedRecord<'_> {
    fn record(&self) -> Result<Value, Failure> {
        let mut record: Value = serde_json::from_slice(self.bytes)?;
        *record
            .pointer_mut(self.pointer)
            .ok_or("record edit path missing")? = self.replacement.clone();
        Ok(RunRecord::new(&serde_json::to_vec(&record)?).validated()?)
    }
}
#[test]
fn accepts_an_independent_complete_historical_result_without_recomputing_it() {
    assert_eq!(
        RunRecord::new(include_bytes!("fixtures/persisted-element.json"))
            .validated()
            .expect("validate schema-1 independent record")["provenance"]["engine_version"],
        json!("0.0.1"),
        "historical engine identity must survive without current defaults or evaluation"
    );
}

#[test]
fn accepts_a_historical_timeline_without_replacing_its_antenna_engine_version() {
    assert_eq!(
        RunRecord::new(include_bytes!("fixtures/persisted-timeline.json"))
            .validated()
            .expect("validate the historical timeline")["provenance"]["antenna"]["engine_version"],
        json!("0.1.0"),
        "historical antenna provenance must survive a release version change unchanged",
    );
}

#[test]
fn retains_an_older_nested_antenna_engine_version() {
    assert_eq!(
        EditedRecord::new(
            include_bytes!("fixtures/persisted-timeline.json"),
            "/provenance/antenna/engine_version",
            json!("0.0.7"),
        )
        .record()
        .expect("validate older antenna metadata")["provenance"]["antenna"]["engine_version"],
        json!("0.0.7"),
        "nested historical engine metadata must be preserved independently of the current version",
    );
}

#[test]
fn rejects_an_empty_nested_antenna_engine_version() {
    assert_eq!(
        EditedRecord::new(
            include_bytes!("fixtures/persisted-timeline.json"),
            "/provenance/antenna/engine_version",
            json!(""),
        )
        .record()
        .expect_err("reject empty antenna engine metadata")
        .source()
        .map(ToString::to_string),
        Some("invalid or incompatible persisted scientific provenance".to_owned()),
        "an engine version must remain a nonempty string even in historical provenance",
    );
}

#[test]
fn rejects_a_null_nested_antenna_engine_version() {
    assert_eq!(
        EditedRecord::new(
            include_bytes!("fixtures/persisted-timeline.json"),
            "/provenance/antenna/engine_version",
            Value::Null,
        )
        .record()
        .expect_err("reject null antenna engine metadata")
        .source()
        .map(ToString::to_string),
        Some("invalid or incompatible persisted scientific provenance".to_owned()),
        "historical compatibility must not accept a missing antenna engine identity",
    );
}

#[test]
fn rejects_a_different_nested_antenna_model_revision() {
    assert_eq!(
        EditedRecord::new(
            include_bytes!("fixtures/persisted-timeline.json"),
            "/provenance/antenna/model_revision",
            json!("unsupported-array-revision"),
        )
        .record()
        .expect_err("reject an incompatible antenna model")
        .source()
        .map(ToString::to_string),
        Some("invalid or incompatible persisted scientific provenance".to_owned()),
        "ignoring historical engine versions must preserve nested scientific revision checks",
    );
}

#[test]
fn rejects_a_different_nested_antenna_reference_version() {
    assert_eq!(
        EditedRecord::new(
            include_bytes!("fixtures/persisted-timeline.json"),
            "/provenance/antenna/references/0/version",
            json!("unsupported-reference-version"),
        )
        .record()
        .expect_err("reject an incompatible antenna reference")
        .source()
        .map(ToString::to_string),
        Some("invalid or incompatible persisted scientific provenance".to_owned()),
        "historical engine compatibility must not ignore scientific reference versions",
    );
}
#[test]
fn accepts_a_historical_failed_ingredient_record_without_its_result() {
    let mut record: Value =
        serde_json::from_str(include_str!("fixtures/persisted-element.json")).expect("fixture");
    record["state"] = json!("failed");
    record["progress"]["completed_points"] = json!(0);
    record
        .as_object_mut()
        .expect("fixture object")
        .remove("result");
    record["error"] = json!({"code":"invalid_element_input","message":"zenith_deg must be finite within [0,180]"});
    record["configuration"]["direction"] = json!({"zenith_deg":-1.0,"azimuth_deg":0.0});
    let validated = RunRecord::new(&serde_json::to_vec(&record).expect("serialize"))
        .validated()
        .expect("validate a historical failed ingredient record");
    assert_eq!(
        json!({
            "code": validated["error"]["code"],
            "result_absent": validated.get("result").is_none(),
        }),
        json!({
            "code": "invalid_element_input",
            "result_absent": true,
        }),
        "the historical failure cause must survive without a result"
    );
}
#[test]
fn retains_the_parser_cause_for_truncated_records() {
    assert_eq!(
        RunRecord::new(b"{\"record_version\":1,")
            .validated()
            .expect_err("reject truncated JSON")
            .source()
            .map(ToString::to_string),
        Some("EOF while parsing a value at line 1 column 20".to_owned()),
        "truncated JSON must retain its parser cause through the public error contract"
    );
}

#[test]
fn rejects_unknown_record_versions() {
    assert_eq!(
        DamagedRecord::new("/record_version", json!(2))
            .reason()
            .expect("exercise public run validity"),
        "unsupported run record_version; supported: 1",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_a_zero_admission_sequence() {
    assert_eq!(
        DamagedRecord::new("/admission_sequence", json!(0))
            .reason()
            .expect("exercise public run validity"),
        "invalid persisted admission sequence or progress",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_progress_beyond_the_total() {
    assert_eq!(
        DamagedRecord::new("/progress/completed_points", json!(2))
            .reason()
            .expect("exercise public run validity"),
        "invalid persisted admission sequence or progress",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_a_total_that_differs_from_the_resolved_workload() {
    assert_eq!(
        DamagedRecord::new("/progress/total_points", json!(2))
            .reason()
            .expect("exercise public run validity"),
        "persisted progress total differs from snapshot",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_unresolved_default_patterns() {
    assert_eq!(
        DamagedRecord::new("/configuration/element_parameters", Value::Null)
            .reason()
            .expect("exercise public run validity"),
        "persisted configuration must contain complete resolved inputs",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_incompatible_scientific_provenance() {
    assert_eq!(
        DamagedRecord::new("/provenance/model_revision", json!("unknown"))
            .reason()
            .expect("exercise public run validity"),
        "invalid or incompatible persisted scientific provenance",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_missing_engine_provenance() {
    assert_eq!(
        DamagedRecord::new("/provenance/engine_version", Value::Null)
            .reason()
            .expect("exercise public run validity"),
        "invalid or incompatible persisted scientific provenance",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_nonobject_provenance() {
    assert_eq!(
        DamagedRecord::new("/provenance", json!(4))
            .reason()
            .expect("exercise public run validity"),
        "invalid persisted provenance",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_terminal_records_without_a_finish_timestamp() {
    assert_eq!(
        DamagedRecord::new("/finished_at", Value::Null)
            .reason()
            .expect("exercise public run validity"),
        "inconsistent persisted lifecycle timestamps",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_success_without_an_execution_start() {
    assert_eq!(
        DamagedRecord::new("/started_at", Value::Null)
            .reason()
            .expect("exercise public run validity"),
        "inconsistent persisted lifecycle timestamps",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_success_with_partial_progress() {
    assert_eq!(
        DamagedRecord::new("/progress/completed_points", json!(0))
            .reason()
            .expect("exercise public run validity"),
        "inconsistent persisted successful outcome",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_success_with_an_uncommitted_cancellation() {
    assert_eq!(
        DamagedRecord::new("/cancellation_requested", json!(true))
            .reason()
            .expect("exercise public run validity"),
        "inconsistent persisted successful outcome",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_missing_successful_results() {
    assert_eq!(
        DamagedRecord::new("/result", Value::Null)
            .reason()
            .expect("exercise public run validity"),
        "successful record is missing its result",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_result_objects_missing_scientific_fields() {
    assert_eq!(
        DamagedRecord::new("/result", json!({"gain_dbi":5}))
            .reason()
            .expect("exercise public run validity"),
        "persisted result is missing zenith_deg",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_malformed_result_numbers() {
    assert_eq!(
        DamagedRecord::new("/result/gain_dbi", json!("5"))
            .reason()
            .expect("exercise public run validity"),
        "persisted result requires number",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_nonobject_results() {
    assert_eq!(
        DamagedRecord::new("/result", json!(5))
            .reason()
            .expect("exercise public run validity"),
        "persisted result requires object",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_undocumented_result_fields() {
    assert_eq!(
        DamagedRecord::new(
            "/result",
            json!({"gain_dbi":5,"zenith_deg":90,"azimuth_deg":32.5,"other":1})
        )
        .reason()
        .expect("exercise public run validity"),
        "unknown persisted result field other",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_unknown_lifecycle_states() {
    assert_eq!(
        DamagedRecord::new("/state", json!("completed"))
            .reason()
            .expect("exercise public run validity"),
        "inconsistent persisted lifecycle timestamps",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_failed_records_without_causes() {
    assert_eq!(
        DamagedRecord::new("/state", json!("failed"))
            .reason()
            .expect("exercise public run validity"),
        "failed record is missing its cause",
        "damaged record must fail for its precise contracted validity rule"
    );
}

#[test]
fn rejects_cancelled_records_with_scientific_results() {
    assert_eq!(
        DamagedRecord::new("/state", json!("cancelled"))
            .reason()
            .expect("exercise public run validity"),
        "unfinished or unsuccessful record contains a scientific result",
        "damaged record must fail for its precise contracted validity rule"
    );
}

struct RecordEdits<'a> {
    edits: &'a [(&'a str, Value)],
}
impl<'a> RecordEdits<'a> {
    fn new(edits: &'a [(&'a str, Value)]) -> Self {
        Self { edits }
    }
}
impl Rejection for RecordEdits<'_> {
    fn reason(&self) -> Result<String, Failure> {
        let mut record: Value =
            serde_json::from_str(include_str!("fixtures/persisted-element.json"))?;
        for (pointer, value) in self.edits {
            if let Some(field) = record.pointer_mut(pointer) {
                *field = value.clone();
            } else {
                record[pointer.trim_start_matches('/')] = value.clone();
            }
        }
        match RunRecord::new(&serde_json::to_vec(&record)?).validated() {
            Ok(record) => Ok(format!("unexpectedly accepted: {record}")),
            Err(cause) => Ok(cause.source().ok_or("missing validity cause")?.to_string()),
        }
    }
}

#[test]
fn rejects_unsupported_snapshot_schema_versions() {
    assert_eq!(
        RecordEdits::new(&[("/configuration/schema_version", json!(2))])
            .reason()
            .expect("exercise persisted validity"),
        "supported schema_version: 1",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_unknown_snapshot_model_revisions() {
    assert_eq!(
        RecordEdits::new(&[("/configuration/model/revision", json!("future"))])
            .reason()
            .expect("exercise persisted validity"),
        "unsupported model/revision for selected workload",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_unknown_states_without_fabricating_a_job() {
    assert_eq!(
        RecordEdits::new(&[
            ("/state", json!("unknown")),
            ("/finished_at", Value::Null),
            ("/result", Value::Null)
        ])
        .reason()
        .expect("exercise persisted validity"),
        "unknown persisted job state",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_causes_on_nonfailed_records() {
    assert_eq!(
        RecordEdits::new(&[(
            "/error",
            json!({"code":"worker_panicked","message":"failure"})
        )])
        .reason()
        .expect("exercise persisted validity"),
        "inconsistent persisted successful outcome",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_unknown_failure_codes() {
    assert_eq!(
        RecordEdits::new(&[
            ("/state", json!("failed")),
            ("/result", Value::Null),
            ("/error", json!({"code":"invented","message":"bad"}))
        ])
        .reason()
        .expect("exercise persisted validity"),
        "unknown persisted failure code",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_empty_failure_messages() {
    assert_eq!(
        RecordEdits::new(&[
            ("/state", json!("failed")),
            ("/result", Value::Null),
            ("/error", json!({"code":"worker_panicked","message":""}))
        ])
        .reason()
        .expect("exercise persisted validity"),
        "invalid persisted failure cause",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_empty_nested_failure_causes() {
    assert_eq!(
        RecordCause::new(
            "failed",
            json!({"code":"worker_panicked","message":"failed","cause":{"message":""}})
        )
        .reason()
        .expect("validate causal metadata"),
        "invalid persisted failure cause",
        "persisted cause metadata must remain structurally consistent"
    );
}

#[test]
fn rejects_interrupted_causes_without_recovery_metadata() {
    assert_eq!(
        RecordCause::new(
            "failed",
            json!({"code":"server_interrupted","message":"interrupted"})
        )
        .reason()
        .expect("validate causal metadata"),
        "invalid persisted recovery cause",
        "persisted cause metadata must remain structurally consistent"
    );
}

#[test]
fn rejects_recovery_metadata_on_successful_jobs() {
    assert_eq!(
        RecordEdits::new(&[("/recovered_at", json!("2026-11-15T01:00:02Z"))])
            .reason()
            .expect("exercise persisted validity"),
        "invalid persisted recovery cause",
        "inconsistent snapshot causes must fail usefully without evaluation"
    );
}

#[test]
fn rejects_nonfailed_records_with_error_metadata() {
    assert_eq!(
        RecordCause::new(
            "cancelled",
            json!({"code":"worker_panicked","message":"failure"})
        )
        .reason()
        .expect("validate causal metadata"),
        "nonfailed record contains a failure cause",
        "persisted cause metadata must remain structurally consistent"
    );
}

struct RecordCause<'a> {
    state: &'a str,
    error: Value,
}
impl<'a> RecordCause<'a> {
    fn new(state: &'a str, error: Value) -> Self {
        Self { state, error }
    }
}
impl Rejection for RecordCause<'_> {
    fn reason(&self) -> Result<String, Failure> {
        RecordEdits::new(&[
            ("/state", json!(self.state)),
            ("/result", Value::Null),
            ("/error", self.error.clone()),
        ])
        .reason()
    }
}

#[test]
fn rejects_invalid_failure_point_indices_in_persisted_causes() {
    assert_eq!(
        RecordCause::new("failed", json!({"code":"invalid_distance_point","message":"failed","index":999,"cause":{"message":"invalid point"}})).reason().expect("validate stored indexed cause"),
        "persisted result number violates schema",
        "a stored failure index must stay inside the accepted bounded grid"
    );
}
#[test]
fn rejects_nonnumeric_failure_messages_in_persisted_causes() {
    assert_eq!(
        RecordCause::new("failed", json!({"code":"worker_panicked","message":4}))
            .reason()
            .expect("validate stored cause type"),
        "persisted result requires string",
        "failure messages must retain their documented textual type"
    );
}

/// One failed persisted record carrying the bound error context, observed
/// through the public persisted-record validity contract.
struct ContextualFailure {
    context: Value,
}
impl ContextualFailure {
    /// Bind the error context without authoring a record.
    fn new(context: Value) -> Self {
        Self { context }
    }
    /// The failed record carrying the bound context.
    fn record(&self) -> Result<Value, Failure> {
        let mut record: Value =
            serde_json::from_str(include_str!("fixtures/persisted-element.json"))?;
        record["state"] = json!("failed");
        record["progress"]["completed_points"] = json!(0);
        record
            .as_object_mut()
            .expect("fixture object")
            .remove("result");
        record["error"] = json!({
            "code": "unsupported_link_budget_input",
            "message": "scenario two-ue, tick 37, link gnb -> ue_1: propagation failure",
            "context": self.context,
            "cause": {"message": "unsupported horizontal_distance_m: observed 5; expected 10 <= horizontal distance <= 5000 m"}
        });
        Ok(record)
    }
    /// The validated record's persisted error payload.
    fn observed(&self) -> Result<Value, Failure> {
        let validated = RunRecord::new(&serde_json::to_vec(&self.record()?)?)
            .validated()
            .map_err(|cause| -> Failure {
                cause.source().expect("validity cause").to_string().into()
            })?;
        Ok(validated["error"].clone())
    }
    /// The validation verdict: "accepted", or the original rejection cause.
    fn verdict(&self) -> String {
        match RunRecord::new(
            &serde_json::to_vec(&self.record().expect("serialize the bound record"))
                .expect("serialize the bound record"),
        )
        .validated()
        {
            Ok(_) => "accepted".to_owned(),
            Err(cause) => cause.source().expect("validity cause").to_string(),
        }
    }
}

#[test]
fn accepts_a_supported_contextual_failure_cause() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue",
            "tick": 37,
            "t_s": 0.0185,
            "ue_id": "ue_1",
            "direction": "downlink",
            "parameter": "/links/ue_1/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }))
        .observed()
        .expect("validate the contextual failure")["context"],
        json!({
            "scenario_id": "two-ue",
            "tick": 37,
            "t_s": 0.0185,
            "ue_id": "ue_1",
            "direction": "downlink",
            "parameter": "/links/ue_1/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }),
        "a complete link context must survive persisted-record validation"
    );
}

#[test]
fn rejects_a_context_without_its_scenario_identity() {
    assert_eq!(
        ContextualFailure::new(json!({"tick": 37})).verdict(),
        "persisted result is missing scenario_id",
        "every error context must identify its scenario"
    );
}

#[test]
fn rejects_a_noninteger_context_tick() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue", "tick": "37", "ue_id": "ue_1"
        }))
        .verdict(),
        "persisted result requires number",
        "a textual tick must fail schema validation"
    );
}

#[test]
fn rejects_an_unknown_context_field() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue", "invented": true
        }))
        .verdict(),
        "unknown persisted result field invented",
        "context fields outside the contract must be rejected"
    );
}

#[test]
fn rejects_an_incomplete_link_context() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue", "tick": 37, "t_s": 0.0185
        }))
        .verdict(),
        "incomplete persisted link failure context",
        "a link context without its ue_id must be rejected"
    );
}

#[test]
fn rejects_a_configuration_context_that_invents_a_tick() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue", "tick": 37,
            "parameter": "/radio/source_temperature_k"
        }))
        .verdict(),
        "incomplete persisted link failure context",
        "a configuration context must not carry link identity"
    );
}

#[test]
fn rejects_a_negative_link_time() {
    assert_eq!(
        ContextualFailure::new(json!({
            "scenario_id": "two-ue", "tick": 37, "t_s": -0.5, "ue_id": "ue_1", "direction": "uplink"
        }))
        .verdict(),
        "invalid persisted link failure time",
        "a link context time must be finite and nonnegative"
    );
}
