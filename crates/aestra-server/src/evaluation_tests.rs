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
        let directory = std::env::var_os("AESTRA_TEST_RUNTIME_ROOT")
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
        "configuration":{"schema_version":3,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v4"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,
                "downlink":{"tx_power_dbm":46.0,"rx_noise_figure_db":7.0},
                "uplink":{"tx_power_dbm":23.0,"rx_noise_figure_db":5.0}},
            "phy":{
                "downlink":{"channel":"pdsch","mcs":3,"tbs_bits":1024,"seed":42,"bitrate_bps":1000.0},
                "uplink":{"channel":"pusch","mcs":3,"tbs_bits":1024,"seed":42,"bitrate_bps":1000.0}},
            "nodes":{
                "gnb":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}}},
            "tick_count":1,"ue_count":1},
        "provenance":{"engine_version":env!("CARGO_PKG_VERSION")}})
}

fn owned_space() -> tempfile::TempDir {
    match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
        Some(root) => tempfile::tempdir_in(root).expect("owned evaluation space"),
        None => tempfile::tempdir().expect("owned evaluation space"),
    }
}

/// A timeline job record bound to the bundled `move-away` scenario identity.
fn move_away_job() -> Value {
    let mut job = timeline_job();
    job["scenario_id"] = json!("move-away");
    job["configuration"]["tick_count"] = json!(1);
    job
}

#[test]
fn classifies_a_missing_scenario_identity_as_a_job_failure() {
    let directory = owned_space();
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&timeline_job(), directory.path(), &Boundary::new(2));
    assert!(
        matches!(outcome, Err(EvaluationFailure::Runtime(_))),
        "a timeline record without a scenario identity is a damaged record and must fail without opening a file; observed {outcome:?}"
    );
}

#[test]
fn evaluates_the_scenario_frames_for_a_scenario_job() {
    let directory = owned_space();
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&move_away_job(), directory.path(), &Boundary::new(0));
    assert!(
        matches!(outcome, Ok(EvaluationOutcome::Cancelled)),
        "a scenario job must evaluate from the parsed in-memory frames; observed {outcome:?}"
    );
}

#[test]
fn rejects_an_unknown_scenario_id_in_the_job_record() {
    let directory = owned_space();
    let mut job = move_away_job();
    job["scenario_id"] = json!("unknown-scenario");
    let outcome = NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
        .expect("parse the bundled scenarios")
        .evaluate(&job, directory.path(), &Boundary::new(2));
    assert!(
        matches!(outcome, Err(EvaluationFailure::Runtime(_))),
        "an unknown scenario id must fail the job as a runtime fault; observed {outcome:?}"
    );
}
