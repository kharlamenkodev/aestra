//! Deterministic global queue and cancellation contracts through real HTTP,
//! every admitted job launched from the bundled scenario catalog.
#[path = "fixtures/controlled.rs"]
mod controlled;
use controlled::{
    CancelMoment, Cancellation, Decision, ErrorContractObservation, FailureQueue, Observation,
    Ordering, PanicContract, RecordObservation, ScenarioContract,
};
use serde_json::{Value, json};

/// The expected FIFO boundary-event sequence of three identical admitted
/// jobs, built from the admitted total carried by the observation.
struct FifoExpectation {
    total: u64,
}
impl FifoExpectation {
    fn of(observation: &Value) -> Self {
        Self {
            total: observation["total"]
                .as_u64()
                .expect("admitted total in the FIFO observation"),
        }
    }
    fn events(&self) -> Value {
        json!((1..=3)
            .map(|sequence| {
                format!(
                    "{sequence}:start:0 {sequence}:point:0 {sequence}:point:1 {sequence}:commit:{}",
                    self.total
                )
            })
            .collect::<Vec<_>>()
            .join(" "))
    }
}

#[test]
fn retains_an_observable_global_queue() {
    assert_eq!(
        Ordering::new("move-away", "queued")
            .observation()
            .expect("observe queue"),
        json!("queued"),
        "second project must remain queued while first evaluation is blocked"
    );
}
#[test]
fn reports_the_executing_job() {
    assert_eq!(
        Ordering::new("move-away", "running")
            .observation()
            .expect("observe running"),
        json!("running"),
        "the evaluation event must correspond to running status"
    );
}

#[test]
fn keeps_status_requests_responsive() {
    assert_eq!(
        Ordering::new("move-away", "responsive")
            .observation()
            .expect("observe public queue"),
        json!("ready"),
        "blocked numerical work must leave health requests responsive"
    );
}

#[test]
fn rejects_cross_project_job_reads() {
    assert_eq!(
        Ordering::new("move-away", "isolation")
            .observation()
            .expect("observe public queue"),
        json!(404),
        "project identities must isolate job access"
    );
}

#[test]
fn assigns_global_admission_order() {
    assert_eq!(
        Ordering::new("move-away", "sequence")
            .observation()
            .expect("observe public queue"),
        json!([1, 2, 3]),
        "admission sequence must be global and independent of timestamps"
    );
}

#[test]
fn executes_fifo_across_projects() {
    let observed = Ordering::new("move-away", "order")
        .observation()
        .expect("observe public queue");
    assert_eq!(
        observed["events"],
        FifoExpectation::of(&observed).events(),
        "one worker must start queued jobs in global FIFO order"
    );
}

#[test]
fn rejects_busy_shutdown() {
    assert_eq!(
        Ordering::new("move-away", "busy")
            .observation()
            .expect("observe public queue"),
        json!(409),
        "busy shutdown must preserve running and queued work"
    );
}

struct CancelCase {
    moment: CancelMoment,
    field: &'static str,
    repeated: bool,
}
impl CancelCase {
    fn new(moment: CancelMoment, field: &'static str, repeated: bool) -> Self {
        Self {
            moment,
            field,
            repeated,
        }
    }
    fn observation(&self) -> Value {
        Cancellation::new("move-away", self.moment, self.field, self.repeated)
            .observation()
            .expect("observe controlled cancellation")
    }
    fn records<T>(
        &self,
        report: impl FnOnce(Value, Value) -> T,
    ) -> Result<T, aestra_server::Failure> {
        Cancellation::new("move-away", self.moment, self.field, self.repeated).records(report)
    }
}

/// The completed progress of one cancelled job next to its admitted total,
/// both observed from the terminal record.
#[derive(Debug)]
struct CompletedProgress {
    completed: u64,
    total: u64,
}
impl CompletedProgress {
    fn of(observation: &Value) -> Self {
        Self {
            completed: observation["completed"]
                .as_u64()
                .expect("completed points in the cancellation observation"),
            total: observation["total"]
                .as_u64()
                .expect("admitted total in the cancellation observation"),
        }
    }
}

#[test]
fn cancels_queued_work() {
    assert_eq!(
        CancelCase::new(CancelMoment::Queued, "/state", false).observation(),
        json!("cancelled"),
        "queued cancellation must publish an immutable cancelled outcome"
    );
}

#[test]
fn prevents_cancelled_queue_execution() {
    assert_eq!(
        CancelCase::new(CancelMoment::Queued, "queued_execution", false).observation(),
        json!(3),
        "the next evaluation event must skip the cancelled queued job"
    );
}

#[test]
fn leaves_queued_progress_at_zero() {
    let progress = CompletedProgress::of(
        &CancelCase::new(CancelMoment::Queued, "/progress/completed_points", false).observation(),
    );
    assert_eq!(
        json!({"completed": progress.completed, "total": progress.total}),
        json!({"completed": 0, "total": progress.total}),
        "queued cancellation must perform no points; observed {progress:?}"
    );
}

#[test]
fn omits_started_time_for_queued_cancel() {
    assert_eq!(
        CancelCase::new(CancelMoment::Queued, "/started_at", false).observation(),
        Value::Null,
        "queued cancellation must not claim execution began"
    );
}

#[test]
fn cancels_running_work_cooperatively() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "/state", false).observation(),
        json!("cancelled"),
        "running cancellation must reach a cancelled terminal outcome"
    );
}

#[test]
fn acknowledges_running_cancel() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "status", false).observation(),
        json!(202),
        "running cancellation must acknowledge the pending request"
    );
}

#[test]
fn retains_repeated_running_requests() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "requested", true).observation(),
        json!(true),
        "repeated requests must retain the recorded cancellation"
    );
}

#[test]
fn keeps_repeated_queue_cancel_stable() {
    assert_eq!(
        CancelCase::new(CancelMoment::Queued, "status", true).observation(),
        json!(200),
        "repeated queued cancellation must return the terminal job"
    );
}

#[test]
fn withholds_cancelled_results() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "result_status", false).observation(),
        json!(404),
        "cancelled jobs must not expose a result over the retired result route"
    );
}

#[test]
fn arbitrates_cancellation_before_commit() {
    assert_eq!(
        CancelCase::new(CancelMoment::Completion, "/state", false).observation(),
        json!("cancelled"),
        "a recorded request must win after evaluation and before commit"
    );
}

#[test]
fn retains_completed_points_when_commit_cancel_wins() {
    let progress = CompletedProgress::of(
        &CancelCase::new(
            CancelMoment::Completion,
            "/progress/completed_points",
            false,
        )
        .observation(),
    );
    assert!(
        progress.completed == progress.total,
        "every evaluated tick must remain counted even when cancellation wins; \
         observed completed {} of admitted total {}",
        progress.completed,
        progress.total
    );
}

#[test]
fn preserves_success_after_late_cancellation() {
    assert_eq!(
        CancelCase::new(CancelMoment::Succeeded, "/state", true).observation(),
        json!("succeeded"),
        "late and repeated cancellation must preserve committed success"
    );
}

#[test]
fn returns_the_actual_late_terminal_response() {
    assert_eq!(
        CancelCase::new(CancelMoment::Succeeded, "status", true).observation(),
        json!(200),
        "late cancellation must return the current terminal job"
    );
}

#[test]
fn preserves_failure_after_late_cancellation() {
    assert_eq!(
        CancelCase::new(CancelMoment::Failed, "/state", true).observation(),
        json!("failed"),
        "late cancellation must preserve committed failure"
    );
}

struct FaultCase {
    panic: bool,
    field: &'static str,
}
impl FaultCase {
    fn new(panic: bool, field: &'static str) -> Self {
        Self { panic, field }
    }
    fn observation(&self) -> Value {
        FailureQueue::new(
            "move-away",
            if self.panic {
                Decision::Panic
            } else {
                Decision::Fail
            },
            self.field,
        )
        .observation()
        .expect("observe worker fault")
    }
}

#[test]
fn advances_after_evaluation_failure() {
    assert_eq!(
        FaultCase::new(false, "continues").observation(),
        json!(2),
        "ordinary failure must release the worker for the next project"
    );
}

#[test]
fn retains_the_original_evaluation_failure() {
    assert_eq!(
        FaultCase::new(false, "/error/message").observation(),
        json!("controlled evaluator rejection"),
        "the failed job must retain the original failure diagnostic"
    );
}

#[test]
fn advances_after_caught_evaluator_panic() {
    assert_eq!(
        FaultCase::new(true, "continues").observation(),
        json!(2),
        "a caught evaluator panic must not starve the queue"
    );
}

#[test]
fn publishes_evaluator_panic_as_failure() {
    assert_eq!(
        FaultCase::new(true, "/error/code").observation(),
        json!("worker_panicked"),
        "an evaluator panic must terminate that job truthfully"
    );
}

#[test]
fn terminates_the_boot_on_runtime_fault() {
    assert_eq!(
        FailureQueue::new("move-away", Decision::Runtime, "cause")
            .observation()
            .expect("observe fatal runtime failure"),
        json!("controlled runtime fault"),
        "runtime failure must terminate the boot with its original cause"
    );
}

#[test]
fn cancels_scenario_work_between_ticks() {
    assert_eq!(
        CancelCase::new(CancelMoment::Point, "/state", false).observation(),
        json!("cancelled"),
        "a launched scenario must stop cooperatively between tick boundaries"
    );
}

#[test]
fn preserves_scenario_completed_tick_progress() {
    let progress = CompletedProgress::of(
        &CancelCase::new(CancelMoment::Point, "/progress/completed_points", false).observation(),
    );
    assert_eq!(
        json!({"completed": progress.completed, "total": progress.total}),
        json!({"completed": 2, "total": progress.total}),
        "two ticks must count when cancellation arrives after the second tick began; \
         observed {progress:?}"
    );
}

#[test]
fn withholds_partial_scenario_results() {
    assert_eq!(
        CancelCase::new(CancelMoment::Point, "result_status", false).observation(),
        json!(404),
        "interrupted scenario rows must never become a complete result"
    );
}

#[test]
fn retains_work_after_submission_client_disconnect() {
    assert_eq!(
        Ordering::new("move-away", "disconnect")
            .observation()
            .expect("disconnect the admission client while evaluation is gated"),
        json!("succeeded"),
        "the owned worker must complete after the submitting HTTP client disconnects"
    );
}

#[test]
fn reports_pending_result_state() {
    assert_eq!(
        Ordering::new("move-away", "pending_result")
            .observation()
            .expect("inspect pending result"),
        json!("running"),
        "unavailable results must expose truthful pending state"
    );
}

#[test]
fn rejects_nonempty_cancellation_actions() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "invalid_action", false).observation(),
        json!(400),
        "cancellation must preserve empty-action input protection"
    );
}

#[test]
fn rejects_foreign_project_cancellation() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "foreign_cancel", false).observation(),
        json!(404),
        "cancellation must preserve project isolation"
    );
}

#[test]
fn returns_committed_success_in_the_cancel_response() {
    assert_eq!(
        CancelCase::new(CancelMoment::Succeeded, "response_state", true).observation(),
        json!("succeeded"),
        "late repeated cancellation must return the actual committed job"
    );
}

#[test]
fn returns_committed_failure_in_the_cancel_response() {
    assert_eq!(
        CancelCase::new(CancelMoment::Failed, "response_state", true).observation(),
        json!("failed"),
        "late repeated cancellation must return the actual failed job"
    );
}

#[test]
fn advances_queued_work_after_running_cancellation() {
    assert_eq!(
        CancelCase::new(CancelMoment::Running, "continues_after_cancel", false).observation(),
        json!(2),
        "cooperative cancellation must release the single worker for already queued work"
    );
}

#[test]
fn preserves_fifo_execution_after_rejected_busy_shutdown() {
    let observed = Ordering::new("move-away", "busy_order")
        .observation()
        .expect("reject shutdown while all three jobs are admitted");
    assert_eq!(
        observed["events"],
        FifoExpectation::of(&observed).events(),
        "a rejected busy shutdown must retain normal FIFO execution across projects"
    );
}

#[test]
fn preserves_the_complete_successful_job_after_late_cancel() {
    CancelCase::new(CancelMoment::Succeeded, "terminal_record", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "late cancellation must preserve the entire committed successful record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn returns_the_complete_successful_job_on_late_cancel() {
    CancelCase::new(CancelMoment::Succeeded, "terminal_response", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "late cancellation must return the entire actual successful record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn preserves_the_complete_failed_job_after_late_cancel() {
    CancelCase::new(CancelMoment::Failed, "terminal_record", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "late cancellation must preserve the entire committed failed record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn returns_the_complete_failed_job_on_late_cancel() {
    CancelCase::new(CancelMoment::Failed, "terminal_response", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "late cancellation must return the entire actual failed record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn preserves_the_repeated_queued_cancel_response() {
    CancelCase::new(CancelMoment::Queued, "repeat_response", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "repeated queued cancellation must retain the same terminal record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn preserves_the_repeated_running_cancel_response() {
    CancelCase::new(CancelMoment::Running, "repeat_response", true)
        .records(|before, after| {
            assert_eq!(
                after, before,
                "repeated running cancellation must retain the same gated request record"
            )
        })
        .expect("observe both complete public job records");
}

#[test]
fn registers_projects_while_evaluation_is_blocked() {
    assert_eq!(
        Ordering::new("move-away", "project_responsive")
            .observation()
            .expect("register a new project while the global worker is blocked"),
        json!(201),
        "numerical execution must leave independent project requests responsive"
    );
}

#[test]
fn documents_the_reachable_worker_panic_error_in_the_served_contract() {
    PanicContract::new("move-away")
        .codes(|allowed, actual| {
            assert!(
                allowed.contains(&actual),
                "expected a served allowed code from {allowed:?}, observed terminal code {actual}"
            )
        })
        .expect("evaluate a caught panic and read the actual served schema");
}

#[test]
fn never_spends_admission_sequence_on_a_rejected_launch() {
    assert_eq!(
        Ordering::new("move-away", "admitted_sequence")
            .observation()
            .expect("reject an unknown scenario before admitting real work"),
        json!(1),
        "a rejected launch must never consume an accepted job's admission slot"
    );
}

#[test]
fn publishes_a_contextual_scientific_failure_in_the_terminal_record() {
    assert_eq!(
        ScenarioContract::new("move-away", "/error/code")
            .observation()
            .expect("evaluate a real core failure and read the reopened record"),
        json!("unsupported_link_budget_input"),
        "a real core-generated failure must keep its scientific category end to end"
    );
}

#[test]
fn publishes_scenario_tick_and_link_context_in_the_terminal_record() {
    assert_eq!(
        ScenarioContract::new("move-away", "/error/context")
            .observation()
            .expect("read the persisted error context"),
        json!({
            "scenario_id": "move-away",
            "tick": 37,
            "t_s": 0.0185,
            "ue_id": "ue_1",
            "direction": "downlink",
            "parameter": "/links/ue_1/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }),
        "the persisted context must identify the scenario, tick, UE and parameter"
    );
}

#[test]
fn publishes_the_original_scientific_cause_in_the_terminal_record() {
    assert_eq!(
        ScenarioContract::new("move-away", "/error/cause")
            .observation()
            .expect("read the persisted original cause"),
        json!({"message": "unsupported horizontal_distance_m: observed 5; expected 10 <= horizontal distance <= 5000 m"}),
        "the original typed scientific cause must be preserved for the user"
    );
}
