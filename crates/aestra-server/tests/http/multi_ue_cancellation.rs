//! Inter-UE cancellation through real HTTP against a real two-UE trajectory.
//! The cancellation request completes while the evaluation waits at the gate
//! immediately before the second UE's tick-zero evaluation, so the exact
//! inter-UE ordering is established without sleeps: the second UE is never
//! evaluated, the terminal record is cancelled with zero completed ticks, no
//! result summary is published, the partial CSV is discarded, the queued
//! follower runs, and a cancellation recorded at the final progress
//! checkpoint still wins over complete calculations.
//!
//! Deep suite: the follower-continuation and final-checkpoint cases each run
//! one committed 20 000-tick scenario through the real service code, so they
//! are classified deep (a full process/resource check), not fast isolated
//! checks; the state/result/artifact observations cancel within tick zero.
#[path = "../fixtures/controlled.rs"]
mod controlled;
use controlled::{FinalCheckpointCancellation, InterUeCancellation, Observation};
use serde_json::json;

#[test]
fn withholds_the_result_after_http_inter_ue_cancellation() {
    assert_eq!(
        InterUeCancellation::new("withheld")
            .observation()
            .expect("cancel a real two-UE job at the inter-UE gate"),
        json!({"state": "cancelled", "result_status": 404}),
        "inter-UE cancellation must commit the cancelled state without a result summary"
    );
}

#[test]
fn discards_output_after_http_inter_ue_cancellation() {
    assert_eq!(
        InterUeCancellation::new("discarded")
            .observation()
            .expect("cancel a real two-UE job at the inter-UE gate"),
        json!({"state": "cancelled", "csv_absent": true}),
        "inter-UE cancellation must discard the partially written CSV after terminal handling"
    );
}

#[test]
fn reports_zero_completed_ticks_after_inter_ue_cancellation() {
    assert_eq!(
        InterUeCancellation::new("/progress/completed_points")
            .observation()
            .expect("cancel a real two-UE job at the inter-UE gate"),
        json!({"completed": 0, "total": 20_000}),
        "a partial tick must never advance completed-tick progress"
    );
}

#[test]
fn continues_with_the_next_job_after_cancellation() {
    assert_eq!(
        InterUeCancellation::new("continues_after_cancel")
            .observation()
            .expect("release the worker for the queued follower"),
        json!("succeeded"),
        "the cancelled job must release the single worker and the queued follower must succeed"
    );
}

#[test]
fn honors_cancellation_at_the_final_checkpoint() {
    assert_eq!(
        FinalCheckpointCancellation::new("move-away", "/state")
            .observation()
            .expect("cancel at the final progress checkpoint"),
        json!("cancelled"),
        "complete calculations must not force successful publication when cancellation wins at the final checkpoint"
    );
}
