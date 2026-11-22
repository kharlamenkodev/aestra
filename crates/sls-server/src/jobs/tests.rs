use super::{JobLifecycle, JobRecords, JobRecovery, JobState, Jobs, ScenarioAdmission};
use crate::Failure;
use crate::result_writer::{Column, ResultWriter};
use crate::workload::ScenarioParsing;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
enum Moment {
    Queued,
    Running,
    BeforeCommit,
    Succeeded,
    Failed,
}
struct StateTrial {
    moment: Moment,
    field: &'static str,
}
impl StateTrial {
    fn new(moment: Moment, field: &'static str) -> Self {
        Self { moment, field }
    }
    fn observation(&self) -> Result<Value, Failure> {
        let directory = match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
            Some(root) => tempfile::tempdir_in(root)?,
            None => tempfile::tempdir()?,
        };
        let schema = serde_json::from_str(include_str!(
            "../../../../docs/api/persisted-observations-v1.json"
        ))?;
        let records = Jobs::new(directory.path(), &schema);
        let job = submit(
            fixture_admission(),
            &records,
            "0b017800-88d7-4bbc-9952-ea33877f80c2",
        );
        let id = job["id"].as_str().ok_or("admitted ID missing")?;
        let lifecycle = JobState::new(directory.path(), &schema);
        if !matches!(self.moment, Moment::Queued) {
            lifecycle.start(id)?.ok_or("start rejected")?;
            if matches!(self.moment, Moment::Running) {
                lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
            }
            if matches!(self.moment, Moment::BeforeCommit | Moment::Succeeded) {
                // One completed point stands in for the evaluated work; the
                // lifecycle contract under test is the arbitration, not the science.
                lifecycle.checkpoint(
                    id,
                    if matches!(self.moment, Moment::Succeeded) {
                        2
                    } else {
                        1
                    },
                )?;
            }
            if matches!(self.moment, Moment::BeforeCommit) {
                lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
            }
            lifecycle.finish(id, self.moment.outcome())?;
            if matches!(self.moment, Moment::Succeeded) {
                // A succeeded timeline record is validated against its job-owned
                // CSV result; stand in the two evaluated rows it claims.
                let path = directory.path().join(format!("{id}.csv"));
                let mut session = crate::result_writer::CsvResultWriter.open(
                    &path,
                    &job["provenance"],
                    &job["configuration"],
                    &[Column::number("tick", "1")],
                )?;
                session.row(&[json!(0)])?;
                session.row(&[json!(1)])?;
                session.finish()?;
            }
        }
        let (status, terminal) = lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
        if self.field == "status" {
            return Ok(json!(status));
        }
        Ok(terminal.pointer(self.field).cloned().unwrap_or(Value::Null))
    }
}
impl Moment {
    /// The terminal evaluation outcome this moment commits.
    fn outcome(&self) -> Result<crate::EvaluationOutcome, crate::EvaluationFailure> {
        match self {
            Self::Failed => Err(crate::EvaluationFailure::Runtime(
                "controlled failure".into(),
            )),
            Self::Running | Self::BeforeCommit => Ok(crate::EvaluationOutcome::Cancelled),
            Self::Queued | Self::Succeeded => {
                Ok(crate::EvaluationOutcome::Complete(json!({"rows": 2})))
            }
        }
    }
}
#[test]
fn cancels_a_queued_job_without_starting_it() {
    assert_eq!(
        StateTrial::new(Moment::Queued, "/started_at")
            .observation()
            .expect("cancel queued record through lifecycle contract"),
        Value::Null,
        "queued cancellation must not invent a started timestamp"
    );
}
#[test]
fn finishes_running_cancellation_without_a_result() {
    assert_eq!(
        StateTrial::new(Moment::Running, "/result")
            .observation()
            .expect("cooperate through public evaluator and lifecycle ports"),
        Value::Null,
        "cancelled execution must withhold scientific results"
    );
}
#[test]
fn arbitrates_a_request_before_terminal_commit() {
    assert_eq!(
        StateTrial::new(Moment::BeforeCommit, "/state")
            .observation()
            .expect("request cancellation before committing a complete evaluation"),
        json!("cancelled"),
        "recorded cancellation must win before the terminal commit"
    );
}
#[test]
fn retains_completed_point_progress_when_cancellation_wins() {
    assert_eq!(
        StateTrial::new(Moment::BeforeCommit, "/progress/completed_points")
            .observation()
            .expect("observe completed scalar point"),
        json!(1),
        "a completed point must count even when its result is withheld"
    );
}
#[test]
fn preserves_a_committed_success_on_late_cancel() {
    assert_eq!(
        StateTrial::new(Moment::Succeeded, "/state")
            .observation()
            .expect("cancel committed success"),
        json!("succeeded"),
        "late cancellation must preserve the actual successful terminal outcome"
    );
}
#[test]
fn preserves_a_committed_failure_on_late_cancel() {
    assert_eq!(
        StateTrial::new(Moment::Failed, "/state")
            .observation()
            .expect("cancel committed numerical failure"),
        json!("failed"),
        "late cancellation must preserve the actual failed terminal outcome"
    );
}
const SCENARIO_TOML: &str = r#"
schema_version = 2
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"

[nodes.gnb]

[nodes.ue]

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue]
position_m = [100.005, 0.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
"#;

/// The resolved scenario admission of the parsed fixture, exactly as the
/// launch route groups it from the parsed catalog definition.
fn fixture_admission() -> ScenarioAdmission {
    let definition = crate::workload::ScenarioText::new(SCENARIO_TOML)
        .parsed()
        .expect("parse fixture scenario");
    ScenarioAdmission::new("fixture-scenario", "Fixture Scenario", &definition)
}

fn submit(admission: ScenarioAdmission, records: &Jobs, project: &str) -> Value {
    records
        .submit_scenario(
            project,
            uuid::Uuid::new_v4(),
            admission,
            &crate::archive::Projects::new(records.directory),
        )
        .expect("admit the resolved scenario atomically")
}

/// One ordering store outside the job directory, so recovery's directory scan
/// sees only job-owned artifacts.
fn ordering_space() -> Result<tempfile::TempDir, Failure> {
    match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
        Some(root) => tempfile::tempdir_in(root).map_err(|cause| cause.into()),
        None => tempfile::tempdir().map_err(|cause| cause.into()),
    }
}

/// Admit through an ordering store outside the job directory, so recovery's
/// directory scan sees only job-owned artifacts.
fn submit_isolated(
    admission: ScenarioAdmission,
    records: &Jobs,
    project: &str,
    order: &std::path::Path,
) -> Value {
    std::fs::create_dir_all(order).expect("create the ordering store");
    records
        .submit_scenario(
            project,
            uuid::Uuid::new_v4(),
            admission,
            &crate::archive::Projects::new(order),
        )
        .expect("admit the resolved scenario atomically")
}

fn scenario_records() -> (tempfile::TempDir, crate::record_schema::ObservationSchemas) {
    let directory = match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
        Some(root) => tempfile::tempdir_in(root).expect("owned store space"),
        None => tempfile::tempdir().expect("owned store space"),
    };
    let schema = serde_json::from_str(include_str!(
        "../../../../docs/api/persisted-observations-v1.json"
    ))
    .expect("load observation schemas");
    (directory, schema)
}

#[test]
fn submit_scenario_records_scenario_id_label_and_tick_count() {
    let (directory, schema) = scenario_records();
    let records = Jobs::new(directory.path(), &schema);
    let job = submit(
        fixture_admission(),
        &records,
        "0b017800-88d7-4bbc-9952-ea33877f80c2",
    );
    assert_eq!(
        json!({"scenario_id": job["scenario_id"], "scenario_label": job["scenario_label"],
            "tick_count": job["configuration"]["tick_count"], "kind": job["configuration"]["kind"]}),
        json!({"scenario_id":"fixture-scenario","scenario_label":"Fixture Scenario",
            "tick_count":2,"kind":"link.uma-los.timeline"}),
        "the admitted job must record the scenario identity, the known tick count and the resolved kind"
    );
}

#[test]
fn submit_scenario_sets_total_points_to_tick_count() {
    let (directory, schema) = scenario_records();
    let records = Jobs::new(directory.path(), &schema);
    let job = submit(
        fixture_admission(),
        &records,
        "0b017800-88d7-4bbc-9952-ea33877f80c2",
    );
    assert_eq!(
        json!({"state": job["state"], "progress": job["progress"]}),
        json!({"state":"queued","progress":{"completed_points":0,"total_points":2}}),
        "a scenario job is admitted complete: no awaiting-ticks state exists"
    );
}

#[test]
fn record_round_trips_scenario_fields() {
    let (directory, schema) = scenario_records();
    let records = Jobs::new(directory.path(), &schema);
    let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
    let job = submit(fixture_admission(), &records, project);
    let id = job["id"].as_str().expect("admitted ID");
    let persisted = records.job(project, id).expect("read the persisted record");
    assert_eq!(
        json!({"scenario_id": persisted["scenario_id"], "scenario_label": persisted["scenario_label"],
            "total_points": persisted["progress"]["total_points"]}),
        json!({"scenario_id":"fixture-scenario","scenario_label":"Fixture Scenario","total_points":2}),
        "the persisted record must round-trip the scenario identity and the atomically known total"
    );
}

#[test]
fn acknowledges_repeated_terminal_cancellation() {
    assert_eq!(
        StateTrial::new(Moment::Running, "status")
            .observation()
            .expect("repeat cancellation after terminal commit"),
        json!(200),
        "terminal cancellation must return the current record idempotently"
    );
}

/// One admitted timeline scenario job taken through the lifecycle directly,
/// so terminal cleanup of the job-owned CSV result is observable in isolation.
enum TrialOutcome {
    Cancelled,
    Failed,
}
impl TrialOutcome {
    fn outcome(&self) -> Result<crate::EvaluationOutcome, crate::EvaluationFailure> {
        match self {
            Self::Cancelled => Ok(crate::EvaluationOutcome::Cancelled),
            Self::Failed => Err(crate::EvaluationFailure::Runtime(
                "controlled failure".into(),
            )),
        }
    }
}

struct TimelineTrial {
    outcome: TrialOutcome,
}

impl TimelineTrial {
    fn failed() -> Self {
        Self {
            outcome: TrialOutcome::Failed,
        }
    }
    fn cancelled() -> Self {
        Self {
            outcome: TrialOutcome::Cancelled,
        }
    }
    /// Publish the terminal record over a pre-existing partial CSV — a run
    /// that stops unfinished always leaves partial rows behind — and report
    /// the persisted state and whether the job-owned CSV result exists afterwards.
    fn observation(&self) -> Result<(Value, bool), Failure> {
        let (directory, schema) = scenario_records();
        let ordering = ordering_space()?;
        let records = Jobs::new(directory.path(), &schema);
        let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
        let id = submit_isolated(fixture_admission(), &records, project, ordering.path())["id"]
            .as_str()
            .expect("admitted ID")
            .to_owned();
        let lifecycle = JobState::new(directory.path(), &schema);
        lifecycle.start(&id)?.ok_or("start rejected")?;
        std::fs::write(
            directory.path().join(format!("{id}.csv")),
            "# provenance: {}\r\n# configuration: {}\r\ntick [1]\r\n",
        )?;
        lifecycle.finish(&id, self.outcome.outcome())?;
        let terminal = lifecycle.cancel(project, &id)?.1;
        Ok((
            terminal["state"].clone(),
            directory.path().join(format!("{id}.csv")).exists(),
        ))
    }
}

/// One timeline scenario job left running with partial CSV rows when its
/// submitting boot dies, recovered by a fresh boot identity.
struct InterruptedTrial;

impl InterruptedTrial {
    /// Recover the interrupted project and report the persisted state and
    /// whether the job-owned CSV result exists afterwards.
    fn observation() -> Result<(Value, bool), Failure> {
        let (directory, schema) = scenario_records();
        let ordering = ordering_space()?;
        let records = Jobs::new(directory.path(), &schema);
        let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
        let id = submit_isolated(fixture_admission(), &records, project, ordering.path())["id"]
            .as_str()
            .expect("admitted ID")
            .to_owned();
        {
            let lifecycle = JobState::new(directory.path(), &schema);
            lifecycle.start(&id)?.ok_or("start rejected")?;
        }
        std::fs::write(
            directory.path().join(format!("{id}.csv")),
            "# provenance: {}\r\n# configuration: {}\r\ntick [1]\r\n0\r\n",
        )?;
        Jobs::new(directory.path(), &schema).recover(project, uuid::Uuid::new_v4())?;
        let terminal = records.job(project, &id)?;
        Ok((
            terminal["state"].clone(),
            directory.path().join(format!("{id}.csv")).exists(),
        ))
    }
}

#[test]
fn a_failed_job_publishes_no_csv() {
    assert_eq!(
        TimelineTrial::failed()
            .observation()
            .expect("observe the failed terminal record"),
        (json!("failed"), false),
        "a failed timeline must discard its partial CSV with the terminal record"
    );
}

#[test]
fn a_cancelled_job_publishes_no_csv() {
    assert_eq!(
        TimelineTrial::cancelled()
            .observation()
            .expect("observe the cancelled terminal record"),
        (json!("cancelled"), false),
        "a cancelled timeline must discard its partial CSV with the terminal record"
    );
}

#[test]
fn an_unfinished_job_publishes_no_csv_after_recovery() {
    assert_eq!(
        InterruptedTrial::observation().expect("observe the recovered record"),
        (json!("failed"), false),
        "recovery must fail the interrupted timeline and discard its partial CSV"
    );
}

#[test]
fn lists_a_seeded_historical_failed_ingredient_record() {
    let (directory, schema) = scenario_records();
    let records = Jobs::new(directory.path(), &schema);
    let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
    let mut record: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/persisted-failed-element.json"
    ))
    .expect("seed fixture");
    record["project_id"] = json!(project);
    std::fs::write(
        directory
            .path()
            .join("7a1d0000-0000-4000-8000-000000000001"),
        serde_json::to_vec(&record).expect("serialize the seeded record"),
    )
    .expect("seed the historical record");
    let jobs = records.all(project).expect("list the seeded record");
    assert_eq!(
        jobs[0]["state"],
        json!("failed"),
        "the seeded failed ingredient record must list under its project"
    );
}

#[test]
fn classifies_a_link_budget_failure_on_terminal_commit() {
    let (directory, schema) = scenario_records();
    let ordering = ordering_space().expect("owned ordering space");
    let records = Jobs::new(directory.path(), &schema);
    let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
    let id = submit_isolated(fixture_admission(), &records, project, ordering.path())["id"]
        .as_str()
        .expect("admitted ID")
        .to_owned();
    let lifecycle = JobState::new(directory.path(), &schema);
    lifecycle
        .start(&id)
        .expect("start the job")
        .expect("queued");
    lifecycle
        .finish(
            &id,
            Err(crate::EvaluationFailure::Budget(
                sls_core::BudgetError::ZeroResponse("ue"),
            )),
        )
        .expect("commit the failed terminal record");
    let terminal = records.job(project, &id).expect("read the terminal record");
    assert_eq!(
        json!({
            "state": terminal["state"],
            "code": terminal["error"]["code"],
            "message_recorded": terminal["error"]["message"]
                .as_str()
                .is_some_and(|message| !message.is_empty()),
        }),
        json!({
            "state": "failed",
            "code": "zero_array_response",
            "message_recorded": true,
        }),
        "a zero-response budget failure must publish its classified failed record"
    );
}
