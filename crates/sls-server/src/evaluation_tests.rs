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
        let job = json!({"configuration":configuration,"provenance":{"engine_version":env!("CARGO_PKG_VERSION")}});
        match NumericalEvaluation::new(self.version).evaluate(&job, &Boundary::new(self.until)) {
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
