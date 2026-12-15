use super::{JobLifecycle, JobRecords, JobRecovery, JobState, Jobs, ScenarioAdmission};
use crate::result_writer::ResultWriter;
use crate::workload::ObservationLayout;
use crate::workload::ScenarioParsing;
use crate::{Failure, RunValidity};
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
        let directory = match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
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
                stand_in_succeeded_csv(directory.path(), &job, id)?;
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
                Ok(crate::EvaluationOutcome::Complete(json!({"rows": 4})))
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
/// Pad one partial row to the full column layout with inert finite cells of
/// the contracted kind: numbers for numeric columns, text for text columns.
fn padded_row(columns: &[crate::result_writer::Column], prefix: Vec<Value>) -> Vec<Value> {
    let mut values = prefix;
    while values.len() < columns.len() {
        let column = &columns[values.len()];
        values.push(match column.kind {
            crate::result_writer::ColumnKind::String => json!("pl"),
            crate::result_writer::ColumnKind::Number => json!(1.0),
        });
    }
    values
}

/// Write the two-row CSV a succeeded two-tick one-UE record claims: the
/// canonical timeline layout with the expected (tick, ue_id) identities.
fn stand_in_succeeded_csv(
    directory: &std::path::Path,
    job: &Value,
    id: &str,
) -> Result<(), Failure> {
    let columns = crate::workload::TimelineLayout::new().columns();
    let path = directory.join(format!("{id}.csv"));
    let mut session = crate::result_writer::CsvResultWriter.open(
        &path,
        &job["provenance"],
        &job["configuration"],
        &columns,
    )?;
    for tick in [0u64, 1] {
        for direction in ["downlink", "uplink"] {
            let values = padded_row(
                &columns,
                vec![
                    json!(tick),
                    json!(f64::from(u32::try_from(tick)?) * 0.0005),
                    json!("ue"),
                    json!(direction),
                ],
            );
            session.row(&values)?;
        }
    }
    session.finish()?;
    Ok(())
}

const SCENARIO_TOML: &str = r#"
schema_version = 3
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"

[phy.downlink]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[phy.uplink]
channel = "pusch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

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

const TWO_UE_TOML: &str = r#"
schema_version = 3
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"

[phy.downlink]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[phy.uplink]
channel = "pusch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[nodes.gnb]

[nodes.ue_1]

[nodes.ue_2]

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue_1]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue_2]
position_m = [150.0, 100.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
"#;

fn two_ue_admission() -> ScenarioAdmission {
    let definition = crate::workload::ScenarioText::new(TWO_UE_TOML)
        .parsed()
        .expect("parse two-UE fixture scenario");
    ScenarioAdmission::new("two-ue-fixture", "Two UE Fixture", &definition)
}

/// The frozen count observation of one submitted admission: the recorded
/// UE count and the tick-based total points of the admitted job.
struct SubmittedCounts {
    admission: ScenarioAdmission,
}
impl SubmittedCounts {
    /// Bind the resolved admission without submitting anything.
    fn new(admission: ScenarioAdmission) -> Self {
        Self { admission }
    }
    /// Submit the bound admission and report its recorded counts.
    fn observed(self) -> Result<Value, Failure> {
        let (directory, schema) = scenario_records();
        let records = Jobs::new(directory.path(), &schema);
        let job = records.submit_scenario(
            "0b017800-88d7-4bbc-9952-ea33877f80c2",
            uuid::Uuid::new_v4(),
            self.admission,
            &crate::archive::Projects::new(records.directory),
        )?;
        Ok(json!({"ue_count": job["configuration"]["ue_count"],
            "total_points": job["progress"]["total_points"]}))
    }
}

#[test]
fn submit_scenario_records_the_derived_ue_count() {
    assert_eq!(
        SubmittedCounts::new(two_ue_admission())
            .observed()
            .expect("admit the resolved scenario atomically"),
        json!({"ue_count":2,"total_points":1}),
        "the admitted job must freeze the roster-derived UE count while progress stays in ticks"
    );
}

/// One completed one-tick two-UE record with a claimed two-row CSV, ready for
/// record or artifact tampering; returns the job directory, schema and id.
struct CompletedPairs {
    _directory: tempfile::TempDir,
    schema: crate::record_schema::ObservationSchemas,
    id: String,
}
impl CompletedPairs {
    fn admitted() -> Result<Self, Failure> {
        let (directory, schema) = scenario_records();
        let records = Jobs::new(directory.path(), &schema);
        let project = "0b017800-88d7-4bbc-9952-ea33877f80c2";
        let job = submit(two_ue_admission(), &records, project);
        let id = job["id"].as_str().ok_or("admitted ID missing")?.to_owned();
        let lifecycle = JobState::new(directory.path(), &schema);
        lifecycle.start(&id)?.ok_or("start rejected")?;
        lifecycle.checkpoint(&id, 1)?;
        lifecycle.finish(
            &id,
            Ok(crate::EvaluationOutcome::Complete(json!({"rows": 4}))),
        )?;
        Ok(Self {
            _directory: directory,
            schema,
            id,
        })
    }
    fn directory(&self) -> &std::path::Path {
        self._directory.path()
    }
    /// Overwrite the job-owned CSV with one row per given (tick, UE identity)
    /// pair, framed with the current canonical header.
    fn rewrite_csv(&self, rows: &[(u64, &str)]) -> Result<(), Failure> {
        self.write_csv(&crate::workload::TimelineLayout::new().columns(), rows)
    }
    /// Overwrite the job-owned CSV with an explicit column layout, so damaged
    /// headers can be exercised against otherwise canonical rows.
    fn write_csv(
        &self,
        columns: &[crate::result_writer::Column],
        rows: &[(u64, &str)],
    ) -> Result<(), Failure> {
        let record: Value =
            serde_json::from_slice(&std::fs::read(self.directory().join(&self.id))?)?;
        let path = self.directory().join(format!("{}.csv", self.id));
        let mut session = crate::result_writer::CsvResultWriter.open(
            &path,
            &record["provenance"],
            &record["configuration"],
            columns,
        )?;
        for (tick, ue_id) in rows {
            for direction in ["downlink", "uplink"] {
                let mut values: Vec<Value> = Vec::with_capacity(columns.len());
                for column in columns {
                    values.push(match column.key.as_str() {
                        "tick" => json!(tick),
                        "t_s" => json!(f64::from(u32::try_from(*tick)?) * 0.0005),
                        "ue_id" => json!(ue_id),
                        "direction" => json!(direction),
                        _ if column.kind == crate::result_writer::ColumnKind::String => json!("pl"),
                        _ => json!(1.0),
                    });
                }
                session.row(&values)?;
            }
        }
        session.finish()?;
        Ok(())
    }
    /// Replace the stored server-owned UE count with the given value.
    fn forge_ue_count(&self, replacement: &serde_json::Value) -> Result<(), Failure> {
        let path = self.directory().join(&self.id);
        let mut record: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        record["configuration"]["ue_count"] = replacement.clone();
        std::fs::write(&path, serde_json::to_vec(&record)?)?;
        Ok(())
    }
    /// Validate the persisted record thoroughly and report the rejection cause.
    fn reason(&self) -> Result<String, Failure> {
        let bytes = std::fs::read(self.directory().join(&self.id))?;
        match crate::run_record::StoredRun::new(&bytes, &self.schema, Some(self.directory()))
            .validated()
        {
            Ok(record) => Ok(format!("unexpectedly accepted: {record}")),
            Err(cause) => Ok(std::error::Error::source(&cause)
                .ok_or("missing validity cause")?
                .to_string()),
        }
    }
}

/// The record-validation rejection of one completed two-UE record whose
/// stored server-owned UE count was replaced with the bound value.
struct ForgedUeCount {
    replacement: Value,
}
impl ForgedUeCount {
    /// Bind the replacement count without tampering with anything.
    fn new(replacement: Value) -> Self {
        Self { replacement }
    }
    /// Complete a record, stand in its rows, forge the stored count and
    /// report the thorough-validation rejection cause.
    fn rejection(&self) -> Result<String, Failure> {
        let completed = CompletedPairs::admitted()?;
        completed.rewrite_csv(&[(0, "ue_1"), (0, "ue_2")])?;
        completed.forge_ue_count(&self.replacement)?;
        completed.reason()
    }
}

#[test]
fn rejects_a_forged_server_owned_ue_count() {
    assert_eq!(
        ForgedUeCount::new(json!(3))
            .rejection()
            .expect("validate the tampered record"),
        "persisted ue_count differs from the node roster",
        "a forged server-owned UE count must fail record validation"
    );
}

#[test]
fn rejects_a_missing_server_owned_ue_count() {
    assert_eq!(
        ForgedUeCount::new(Value::Null)
            .rejection()
            .expect("validate the tampered record"),
        "invalid persisted ue_count",
        "a removed server-owned UE count must fail record validation"
    );
}

/// One ordering store outside the job directory, so recovery's directory scan
/// sees only job-owned artifacts.
fn ordering_space() -> Result<tempfile::TempDir, Failure> {
    match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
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
    let directory = match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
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
            "tick_count": job["configuration"]["tick_count"], "ue_count": job["configuration"]["ue_count"],
            "kind": job["configuration"]["kind"]}),
        json!({"scenario_id":"fixture-scenario","scenario_label":"Fixture Scenario",
            "tick_count":2,"ue_count":1,"kind":"link.uma-los.timeline"}),
        "the admitted job must record the scenario identity, the server-derived counts and the resolved kind"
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

/// The repeated-progress observation of one running job: equal completed-tick
/// counts remain valid cancellation polls and must not rewrite progress.
struct RepeatedCountTrial {
    project: &'static str,
}
impl RepeatedCountTrial {
    /// Bind the project identity without submitting anything.
    fn new(project: &'static str) -> Self {
        Self { project }
    }
    /// The permission of the same completed count before and after a
    /// cancellation request, plus the unchanged persisted progress.
    fn observed(&self) -> Result<Value, Failure> {
        let (directory, schema) = scenario_records();
        let records = Jobs::new(directory.path(), &schema);
        let job = submit(fixture_admission(), &records, self.project);
        let id = job["id"].as_str().ok_or("admitted ID missing")?;
        let lifecycle = JobState::new(directory.path(), &schema);
        lifecycle.start(id)?.ok_or("start rejected")?;
        let before = lifecycle.checkpoint(id, 0)?;
        lifecycle.cancel(self.project, id)?;
        let after = lifecycle.checkpoint(id, 0)?;
        let persisted = records.job(self.project, id)?;
        Ok(json!({
            "before": before,
            "after": after,
            "progress": persisted["progress"]["completed_points"],
        }))
    }
}

#[test]
fn accepts_repeated_completed_tick_counts() {
    assert_eq!(
        RepeatedCountTrial::new("0b017800-88d7-4bbc-9952-ea33877f80c2")
            .observed()
            .expect("poll equal progress counts through the lifecycle contract"),
        json!({"before": true, "after": false, "progress": 0}),
        "an equal completed-tick count must remain a valid poll that observes the new cancellation"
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

struct CorruptedPairs {
    rows: &'static [(u64, &'static str)],
}
impl CorruptedPairs {
    fn observation(&self) -> Result<String, Failure> {
        let completed = CompletedPairs::admitted()?;
        completed.rewrite_csv(self.rows)?;
        completed.reason()
    }
}

#[test]
fn rejects_a_duplicate_ue_observation() {
    assert_eq!(
        CorruptedPairs {
            rows: &[(0, "ue_1"), (0, "ue_1")]
        }
        .observation()
        .expect("validate the corrupted pair sequence"),
        "stored result row ue_id mismatch",
        "a duplicated UE observation must be rejected by identity, not pass on row count"
    );
}

#[test]
fn rejects_a_missing_ue_observation() {
    assert_eq!(
        CorruptedPairs {
            rows: &[(0, "ue_1")]
        }
        .observation()
        .expect("validate the corrupted pair sequence"),
        "stored result row count differs from the persisted summary",
        "an incomplete pair coverage must be rejected against the checked summary"
    );
}

#[test]
fn rejects_an_unknown_ue_observation() {
    assert_eq!(
        CorruptedPairs {
            rows: &[(0, "ue_1"), (0, "ue_3")]
        }
        .observation()
        .expect("validate the corrupted pair sequence"),
        "stored result row ue_id mismatch",
        "an observation for a UE outside the frozen roster must be rejected"
    );
}

#[test]
fn rejects_reordered_observations() {
    assert_eq!(
        CorruptedPairs {
            rows: &[(0, "ue_2"), (0, "ue_1")]
        }
        .observation()
        .expect("validate the corrupted pair sequence"),
        "stored result row ue_id mismatch",
        "the correct pair set in noncanonical order must be rejected"
    );
}

#[test]
fn rejects_a_canonical_identity_at_an_incorrect_tick() {
    assert_eq!(
        CorruptedPairs {
            rows: &[(1, "ue_1"), (0, "ue_2")]
        }
        .observation()
        .expect("validate the corrupted pair sequence"),
        "stored result row tick mismatch",
        "a canonically identified row at the wrong tick must be rejected by the tick check"
    );
}

/// The record-validation rejection of one completed two-UE record whose CSV
/// header was damaged in the bound way.
struct DamagedHeader {
    damage: &'static str,
}
impl DamagedHeader {
    /// Bind the damage kind ("missing-ue-id" or "extra-column").
    fn new(damage: &'static str) -> Self {
        Self { damage }
    }
    /// Complete a record, overwrite its CSV with canonically identified rows
    /// framed by the damaged header, and report the validation rejection cause.
    fn rejection(&self) -> Result<String, Failure> {
        let completed = CompletedPairs::admitted()?;
        let columns: Vec<crate::result_writer::Column> = match self.damage {
            "missing-ue-id" => crate::workload::TimelineLayout::new()
                .columns()
                .into_iter()
                .filter(|column| column.key != "ue_id")
                .collect(),
            "extra-column" => {
                let mut columns = crate::workload::TimelineLayout::new().columns();
                columns.push(crate::result_writer::Column::number("extra", "1"));
                columns
            }
            other => return Err(format!("unknown header damage: {other}").into()),
        };
        completed.write_csv(&columns, &[(0, "ue_1"), (0, "ue_2")])?;
        completed.reason()
    }
}

#[test]
fn rejects_a_header_missing_the_ue_id_column() {
    assert_eq!(
        DamagedHeader::new("missing-ue-id")
            .rejection()
            .expect("validate the damaged header"),
        "stored result header is not the current timeline header",
        "a header missing the ue_id identity column must be rejected exactly"
    );
}

#[test]
fn rejects_a_header_with_an_extra_column() {
    assert_eq!(
        DamagedHeader::new("extra-column")
            .rejection()
            .expect("validate the damaged header"),
        "stored result header is not the current timeline header",
        "a header carrying an extra column must be rejected exactly"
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
                aestra_core::BudgetError::ZeroResponse("ue"),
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

/// One terminal commit of a bound real contextual scenario failure,
/// reporting the persisted error payload of the reopened record.
struct ScenarioFailureTrial {
    field: &'static str,
    value: f64,
    requirement: &'static str,
}
impl ScenarioFailureTrial {
    /// Bind the original scientific cause of the scenario failure.
    fn new(field: &'static str, value: f64, requirement: &'static str) -> Self {
        Self {
            field,
            value,
            requirement,
        }
    }
    /// The failure carrying the bound cause at the documented link.
    fn failure(&self) -> crate::EvaluationFailure {
        crate::EvaluationFailure::Scenario(crate::workload::ScenarioEvaluationError::link(
            "fixture-scenario",
            37,
            0.0185,
            "ue_1",
            aestra_core::LinkDirection::Downlink,
            crate::workload::ScenarioCause::Budget(aestra_core::BudgetError::Propagation(
                aestra_core::LosError::Unsupported(self.field, self.value, self.requirement),
            )),
        ))
    }
    /// Commit the bound failure and report the persisted error payload.
    fn observed(&self) -> Result<Value, Failure> {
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
        lifecycle.finish(&id, Err(self.failure()))?;
        Ok(records.job(project, &id)?["error"].clone())
    }
}

#[test]
fn classifies_a_contextual_scenario_failure_on_terminal_commit() {
    assert_eq!(
        ScenarioFailureTrial::new(
            "horizontal_distance_m",
            5.0,
            "10 <= horizontal distance <= 5000 m"
        )
        .observed()
        .expect("commit the contextual failure"),
        json!({
            "code": "unsupported_link_budget_input",
            "message": "scenario fixture-scenario, tick 37, link gnb -> ue_1: propagation: unsupported horizontal_distance_m: observed 5; expected 10 <= horizontal distance <= 5000 m",
            "context": {
                "scenario_id": "fixture-scenario",
                "tick": 37,
                "t_s": 0.0185,
                "ue_id": "ue_1",
                "direction": "downlink",
                "parameter": "/links/ue_1/downlink/horizontal_distance_m",
                "observed": "5",
                "expected": "10 <= horizontal distance <= 5000 m"
            },
            "cause": {"message": "unsupported horizontal_distance_m: observed 5; expected 10 <= horizontal distance <= 5000 m"}
        }),
        "the typed scenario failure must publish its category, context and original cause"
    );
}

/// One failed terminal commit whose partial CSV path is an unremovable
/// directory, observing the propagated cleanup fault and the durable record.
struct CleanupFaultTrial {
    outcome: TrialOutcome,
}
impl CleanupFaultTrial {
    /// Bind the terminal evaluation outcome of the trial.
    fn new(outcome: TrialOutcome) -> Self {
        Self { outcome }
    }
    /// The cleanup-fault observation: whether the fault propagated, the
    /// committed state and code, and whether the orphaned path survives.
    fn observation(&self) -> Result<Value, Failure> {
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
        std::fs::create_dir(directory.path().join(format!("{id}.csv")))?;
        let fault = lifecycle
            .finish(&id, self.outcome.outcome())
            .expect_err("the cleanup fault must propagate after the terminal commit");
        let terminal = records.job(project, &id)?;
        Ok(json!({
            "cleanup_fault": !fault.to_string().is_empty(),
            "state": terminal["state"],
            "code": terminal["error"]["code"],
            "csv_path_exists": directory.path().join(format!("{id}.csv")).exists(),
        }))
    }
}

#[test]
fn reports_a_cleanup_fault_without_reverting_the_terminal_record() {
    assert_eq!(
        CleanupFaultTrial::new(TrialOutcome::Failed)
            .observation()
            .expect("observe the cleanup fault"),
        json!({
            "cleanup_fault": true,
            "state": "failed",
            "code": "worker_evaluation_failed",
            "csv_path_exists": true
        }),
        "a cleanup fault must reach the operational path with the terminal record committed"
    );
}
