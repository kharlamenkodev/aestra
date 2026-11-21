use crate::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Failure, JobEvaluation,
    NumericalEvaluation,
};
use serde_json::{Value, json};

struct Boundary {
    until: u64,
}
impl Boundary {
    fn new(until: u64) -> Self {
        Self { until }
    }
}
impl EvaluationProgress for Boundary {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        Ok(completed < self.until)
    }
}
#[derive(Debug, PartialEq)]
enum Outcome {
    Complete,
    Cancelled,
    Runtime,
    Numerical,
}
struct EvaluationCase {
    version: &'static str,
    malformed: bool,
    until: u64,
}
impl EvaluationCase {
    fn new(version: &'static str, malformed: bool, until: u64) -> Self {
        Self {
            version,
            malformed,
            until,
        }
    }
    fn outcome(&self) -> Outcome {
        let configuration = if self.malformed {
            Value::Null
        } else {
            json!({"kind":"antenna.element.evaluate","schema_version":1,"model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0}})
        };
        let job = json!({"id":"9c384ad3-17f8-42a3-ab88-31c15d9249c2","configuration":configuration,"provenance":{"engine_version":env!("CARGO_PKG_VERSION")}});
        let directory = std::env::var_os("SLS_TEST_RUNTIME_ROOT")
            .map_or_else(tempfile::tempdir, tempfile::tempdir_in)
            .expect("owned evaluation space");
        match NumericalEvaluation::bundled(self.version)
            .expect("parse the bundled scenarios")
            .evaluate(&job, directory.path(), &Boundary::new(self.until))
        {
            Ok(EvaluationOutcome::Complete(_)) => Outcome::Complete,
            Ok(EvaluationOutcome::Cancelled) => Outcome::Cancelled,
            Err(EvaluationFailure::Runtime(_)) => Outcome::Runtime,
            Err(_) => Outcome::Numerical,
        }
    }
}
#[test]
fn rejects_an_incompatible_worker_engine() {
    assert_eq!(
        EvaluationCase::new("incompatible-engine", false, 2).outcome(),
        Outcome::Runtime,
        "a worker must preserve the admitted engine version boundary"
    );
}
#[test]
fn rejects_a_damaged_admitted_configuration() {
    assert_eq!(
        EvaluationCase::new(env!("CARGO_PKG_VERSION"), true, 2).outcome(),
        Outcome::Runtime,
        "a damaged snapshot must fail the runtime rather than produce science"
    );
}
#[test]
fn cooperates_before_the_scalar_point() {
    assert_eq!(
        EvaluationCase::new(env!("CARGO_PKG_VERSION"), false, 0).outcome(),
        Outcome::Cancelled,
        "a refused initial boundary must prevent scalar evaluation"
    );
}
#[test]
fn cooperates_after_the_scalar_point() {
    assert_eq!(
        EvaluationCase::new(env!("CARGO_PKG_VERSION"), false, 1).outcome(),
        Outcome::Cancelled,
        "a refused final boundary must withhold the evaluated scalar result"
    );
}

fn timeline_job() -> Value {
    json!({"id":"9c384ad3-17f8-42a3-ab88-31c15d9249c2",
        "configuration":{"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"total_conducted_power_dbm":46.0,"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,"ue_noise_figure_db":7.0},
            "nodes":{
                "gnb":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
                    "element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "position_m":[0.0,0.0,25.0]},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}}},
            "tick_count":1},
        "provenance":{"engine_version":env!("CARGO_PKG_VERSION")}})
}

fn tick_frame() -> Value {
    json!({"ue":{"position_m":[100.0,0.0,1.5],
        "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}})
}

fn owned_space() -> tempfile::TempDir {
    match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
        Some(root) => tempfile::tempdir_in(root).expect("owned evaluation space"),
        None => tempfile::tempdir().expect("owned evaluation space"),
    }
}

fn timeline_with_store() -> (tempfile::TempDir, Value) {
    let directory = owned_space();
    let mut appender = crate::tick_store::TickStore::new(
        &directory
            .path()
            .join("9c384ad3-17f8-42a3-ab88-31c15d9249c2.ticks"),
    )
    .appender()
    .expect("open the job store");
    appender.append(&tick_frame()).expect("append the tick");
    appender.sync().expect("sync the store");
    (directory, timeline_job())
}

fn completed_summary(outcome: Result<EvaluationOutcome, EvaluationFailure>) -> Value {
    match outcome {
        Ok(EvaluationOutcome::Complete(result)) => result,
        observed => panic!("a timeline job must complete from its store; observed {observed:?}"),
    }
}

fn csv_rows(directory: &std::path::Path) -> Result<Value, Failure> {
    let path = directory.join("9c384ad3-17f8-42a3-ab88-31c15d9249c2.csv");
    let text = std::fs::read_to_string(&path)?;
    let mut lines = text.split("\r\n").filter(|line| !line.is_empty());
    let mut header = None;
    let mut metadata = 0usize;
    let mut rows = Vec::new();
    for line in lines.by_ref() {
        if line.starts_with("# ") {
            metadata += 1;
            continue;
        }
        header = Some(line.split(',').map(str::to_owned).collect::<Vec<_>>());
        break;
    }
    let header = header.ok_or("CSV result header missing")?;
    if metadata != 2 {
        return Err("CSV result metadata section must carry two entries".into());
    }
    for line in lines {
        let record = line.split(',').collect::<Vec<_>>();
        if record.len() != header.len() {
            return Err("CSV row width differs from its header".into());
        }
        let row: serde_json::Map<String, Value> = header
            .iter()
            .zip(record)
            .map(|(name, field)| {
                let key = name
                    .split_once(" [")
                    .map_or(name.as_str(), |(key, _)| key)
                    .to_owned();
                let value = field
                    .parse::<f64>()
                    .map_or_else(|_| json!(field), |number| json!(number));
                (key, value)
            })
            .collect();
        rows.push(json!([
            row["tick"],
            [
                row["ue_position_m_x"],
                row["ue_position_m_y"],
                row["ue_position_m_z"]
            ]
        ]));
    }
    Ok(Value::Array(rows))
}

fn completed_csv_rows(directory: &std::path::Path, job: &Value) -> Result<Value, Failure> {
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(job, directory, &Boundary::new(2));
    completed_summary(outcome);
    csv_rows(directory)
}

#[test]
fn evaluates_the_stored_tick_from_the_job_owned_store() {
    let (directory, job) = timeline_with_store();
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&job, directory.path(), &Boundary::new(2));
    assert_eq!(
        completed_summary(outcome),
        json!({"rows": 1}),
        "the timeline must complete with only the row count summary"
    );
}

#[test]
fn writes_the_evaluated_row_to_the_job_owned_csv_result() {
    let (directory, job) = timeline_with_store();
    assert_eq!(
        completed_csv_rows(directory.path(), &job).expect("evaluate and read the CSV result"),
        json!([[0.0, [100.0, 0.0, 1.5]]]),
        "the stored tick must be evaluated as row zero with its own geometry"
    );
}

#[test]
fn classifies_a_missing_tick_store_as_a_job_failure() {
    let directory = owned_space();
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&timeline_job(), directory.path(), &Boundary::new(2));
    assert!(
        matches!(outcome, Err(EvaluationFailure::TickStore(_))),
        "a missing tick store must fail the job, not the worker; observed {outcome:?}"
    );
}

#[test]
fn selects_the_parsed_in_memory_frames_for_a_scenario_job() {
    let directory = owned_space();
    let mut job = timeline_job();
    job["scenario_id"] = json!("move-away");
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&job, directory.path(), &Boundary::new(0));
    assert!(
        matches!(outcome, Ok(EvaluationOutcome::Cancelled)),
        "a scenario job must evaluate from the parsed in-memory frames; observed {outcome:?}"
    );
}

#[test]
fn rejects_an_unknown_scenario_id_in_the_job_record() {
    let directory = owned_space();
    let mut job = timeline_job();
    job["scenario_id"] = json!("unknown-scenario");
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&job, directory.path(), &Boundary::new(2));
    assert!(
        matches!(outcome, Err(EvaluationFailure::Runtime(_))),
        "an unknown scenario id must fail the job as a runtime fault; observed {outcome:?}"
    );
}
