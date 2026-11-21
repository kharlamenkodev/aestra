//! Deterministic global queue and cancellation contracts through real HTTP.
#[path = "fixtures/controlled.rs"]
mod controlled;
use controlled::{
    CancelMoment, Cancellation, Decision, ErrorContractObservation, FailureQueue, Observation,
    Ordering, PanicContract, RecordObservation,
};
use serde_json::{Value, json};

struct Scalar {
    zenith: f64,
}
impl Scalar {
    fn new(zenith: f64) -> Self {
        Self { zenith }
    }
    fn configuration(&self) -> Value {
        json!({"kind":"antenna.element.evaluate","schema_version":1,"model":{"id":"3gpp-element"},"direction":{"zenith_deg":self.zenith,"azimuth_deg":0}})
    }
}

#[test]
fn retains_an_observable_global_queue() {
    assert_eq!(
        Ordering::new(Scalar::new(90.0).configuration(), "queued")
            .observation()
            .expect("observe queue"),
        json!("queued"),
        "second project must remain queued while first evaluation is blocked"
    );
}
#[test]
fn reports_the_executing_job() {
    assert_eq!(
        Ordering::new(Scalar::new(90.0).configuration(), "running")
            .observation()
            .expect("observe running"),
        json!("running"),
        "the evaluation event must correspond to running status"
    );
}

#[test]
fn keeps_status_requests_responsive() {
    assert_eq!(
        Ordering::new(Scalar::new(91.0).configuration(), "responsive")
            .observation()
            .expect("observe public queue"),
        json!("ready"),
        "blocked numerical work must leave health requests responsive"
    );
}

#[test]
fn rejects_cross_project_job_reads() {
    assert_eq!(
        Ordering::new(Scalar::new(92.0).configuration(), "isolation")
            .observation()
            .expect("observe public queue"),
        json!(404),
        "project identities must isolate job access"
    );
}

#[test]
fn assigns_global_admission_order() {
    assert_eq!(
        Ordering::new(Scalar::new(93.0).configuration(), "sequence")
            .observation()
            .expect("observe public queue"),
        json!([1, 2, 3]),
        "admission sequence must be global and independent of timestamps"
    );
}

#[test]
fn executes_fifo_across_projects() {
    assert_eq!(
        Ordering::new(Scalar::new(94.0).configuration(), "order")
            .observation()
            .expect("observe public queue"),
        json!(
            "1:start:0 1:point:0 1:point:1 1:commit:1 2:start:0 2:point:0 2:point:1 2:commit:1 3:start:0 3:point:0 3:point:1 3:commit:1"
        ),
        "one worker must start queued jobs in global FIFO order"
    );
}

#[test]
fn rejects_busy_shutdown() {
    assert_eq!(
        Ordering::new(Scalar::new(95.0).configuration(), "busy")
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
        Cancellation::new(
            Scalar::new(96.0).configuration(),
            self.moment,
            self.field,
            self.repeated,
        )
        .observation()
        .expect("observe controlled cancellation")
    }
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, sls_server::Failure> {
        Cancellation::new(
            Scalar::new(96.0).configuration(),
            self.moment,
            self.field,
            self.repeated,
        )
        .records(report)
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
    assert_eq!(
        CancelCase::new(CancelMoment::Queued, "/progress/completed_points", false).observation(),
        json!(0),
        "queued cancellation must perform no points"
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
    assert_eq!(
        CancelCase::new(
            CancelMoment::Completion,
            "/progress/completed_points",
            false
        )
        .observation(),
        json!(1),
        "a completed scalar point must remain counted even when cancellation wins"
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
            Scalar::new(97.0).configuration(),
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
        FailureQueue::new(
            Scalar::new(98.0).configuration(),
            Decision::Runtime,
            "cause"
        )
        .observation()
        .expect("observe fatal runtime failure"),
        json!("controlled runtime fault"),
        "runtime failure must terminate the boot with its original cause"
    );
}
struct SweepCase {
    angular: bool,
    field: &'static str,
}
impl SweepCase {
    fn new(angular: bool, field: &'static str) -> Self {
        Self { angular, field }
    }
    fn observation(&self) -> Value {
        let configuration = if self.angular {
            json!({"kind":"antenna.array.sweep","schema_version":1,"model":{"id":"3gpp-array"},"carrier_hz":3.5e9,"origin_m":[0,0,25],"distance_m":35,"grid":{"zenith":{"start_deg":90,"end_deg":90,"samples":1,"end":"included"},"azimuth":{"start_deg":0,"end_deg":60,"samples":3,"end":"included"}},"gnb":{},"ue":{}})
        } else {
            let mut configuration: Value = serde_json::from_str(include_str!(
                "../../../docs/science/reference/distance/configuration.json"
            ))
            .expect("independent distance input");
            configuration["grid"]["samples"] = json!(3);
            configuration
        };
        Cancellation::new(configuration, CancelMoment::Point, self.field, false)
            .observation()
            .expect("cancel between controlled sweep points")
    }
}
#[test]
fn cancels_angular_work_between_points() {
    assert_eq!(
        SweepCase::new(true, "/state").observation(),
        json!("cancelled"),
        "angular sweep must stop cooperatively"
    );
}
#[test]
fn preserves_angular_completed_point_progress() {
    assert_eq!(
        SweepCase::new(true, "/progress/completed_points").observation(),
        json!(2),
        "two points must count when cancellation arrives after the second point began"
    );
}
#[test]
fn withholds_partial_angular_results() {
    assert_eq!(
        SweepCase::new(true, "result_status").observation(),
        json!(404),
        "interrupted angular rows must never become a complete result"
    );
}
#[test]
fn cancels_distance_work_between_points() {
    assert_eq!(
        SweepCase::new(false, "/state").observation(),
        json!("cancelled"),
        "distance sweep must stop cooperatively"
    );
}
#[test]
fn preserves_distance_completed_point_progress() {
    assert_eq!(
        SweepCase::new(false, "/progress/completed_points").observation(),
        json!(2),
        "two points must count when cancellation arrives after the second point began"
    );
}
#[test]
fn withholds_partial_distance_results() {
    assert_eq!(
        SweepCase::new(false, "result_status").observation(),
        json!(404),
        "interrupted distance rows must never become a complete result"
    );
}

#[test]
fn retains_work_after_submission_client_disconnect() {
    assert_eq!(
        Ordering::new(Scalar::new(99.0).configuration(), "disconnect")
            .observation()
            .expect("disconnect the admission client while evaluation is gated"),
        json!("succeeded"),
        "the owned worker must complete after the submitting HTTP client disconnects"
    );
}

#[test]
fn reports_pending_result_state() {
    assert_eq!(
        Ordering::new(Scalar::new(100.0).configuration(), "pending_result")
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
    assert_eq!(
        Ordering::new(Scalar::new(101.0).configuration(), "busy_order")
            .observation()
            .expect("reject shutdown while all three jobs are admitted"),
        json!(
            "1:start:0 1:point:0 1:point:1 1:commit:1 2:start:0 2:point:0 2:point:1 2:commit:1 3:start:0 3:point:0 3:point:1 3:commit:1"
        ),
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
        Ordering::new(Scalar::new(102.0).configuration(), "project_responsive")
            .observation()
            .expect("register a new project while the global worker is blocked"),
        json!(201),
        "numerical execution must leave independent project requests responsive"
    );
}

#[test]
fn documents_the_reachable_worker_panic_error_in_the_served_contract() {
    PanicContract::new(Scalar::new(103.0).configuration())
        .codes(|allowed, actual| {
            assert!(
                allowed.contains(&actual),
                "expected a served allowed code from {allowed:?}, observed terminal code {actual}"
            )
        })
        .expect("evaluate a caught panic and read the actual served schema");
}

#[test]
fn allocates_fifo_order_only_after_configuration_validation_succeeds() {
    assert_eq!(
        Ordering::new(Scalar::new(90.0).configuration(), "admitted_sequence")
            .observation()
            .expect("reject an invalid request before admitting real work"),
        json!(1),
        "a rejected request must never consume an accepted job's admission slot"
    );
}
