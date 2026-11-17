use super::{JobLifecycle, JobRecords, JobState, Jobs};
use crate::{EvaluationProgress, Failure, JobEvaluation, NumericalEvaluation};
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
        let job = records.submit("0b017800-88d7-4bbc-9952-ea33877f80c2", uuid::Uuid::new_v4(), json!({"configuration":{"kind":"antenna.element.evaluate","schema_version":1,"model":{"id":"3gpp-element"},"direction":{"zenith_deg":if matches!(self.moment, Moment::Failed) { -1.0 } else { 90.0 },"azimuth_deg":32.5}}}), &crate::archive::Projects::new(directory.path())).map_err(|cause| cause.to_string())?;
        let id = job["id"].as_str().ok_or("admitted ID missing")?;
        let lifecycle = JobState::new(directory.path(), &schema);
        if !matches!(self.moment, Moment::Queued) {
            let running = lifecycle.start(id)?.ok_or("start rejected")?;
            if matches!(self.moment, Moment::Running) {
                lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
            }
            let outcome = NumericalEvaluation::new(env!("CARGO_PKG_VERSION")).evaluate(
                &running,
                directory.path(),
                &Progress::new(&lifecycle, id),
            );
            if matches!(self.moment, Moment::BeforeCommit) {
                lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
            }
            lifecycle.finish(id, outcome)?;
        }
        let (status, terminal) = lifecycle.cancel("0b017800-88d7-4bbc-9952-ea33877f80c2", id)?;
        if self.field == "status" {
            return Ok(json!(status));
        }
        Ok(terminal.pointer(self.field).cloned().unwrap_or(Value::Null))
    }
}
struct Progress<'a> {
    job: &'a JobState<'a>,
    id: &'a str,
}
impl<'a> Progress<'a> {
    fn new(job: &'a JobState<'a>, id: &'a str) -> Self {
        Self { job, id }
    }
}
impl EvaluationProgress for Progress<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        self.job.checkpoint(self.id, completed)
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
