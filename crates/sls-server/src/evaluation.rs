use crate::Failure;
use crate::workload::{Configuration, CooperativeEvaluation, Workload};
use serde_json::Value;

/// A cooperative boundary after exactly this many successful evaluation points.
pub trait EvaluationProgress {
    /// Publish monotonic completed points (at most the admitted total) and permit the next point.
    /// A false response forbids another point; a point already permitted may finish.
    /// Boundary failures are runtime faults and must propagate without continued evaluation.
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure>;
}

/// The complete scientific result or an explicitly interrupted evaluation.
pub enum EvaluationOutcome {
    /// All points evaluated; terminal publication still arbitrates cancellation.
    Complete(Value),
    /// No partial scientific result is available.
    Cancelled,
}

/// An owned evaluator used by the single server worker, independently of HTTP.
pub trait JobEvaluation: Send + Sync {
    /// Evaluate the immutable admitted snapshot, cooperating at each point boundary.
    /// Complete requires every point and final progress; cancelled exposes no partial table.
    /// Runtime failures terminate the boot. Other failures terminate this job and release the queue.
    /// An unwinding evaluator must release its owned resources and remain usable for the next job;
    /// its panic becomes worker_panicked, with the panic hook retaining the original diagnostic.
    fn evaluate(
        &self,
        job: &Value,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, crate::EvaluationFailure>;
}

/// The numerical engine version bound to this worker's accepted snapshots.
pub struct NumericalEvaluation<'a> {
    version: &'a str,
}
impl<'a> NumericalEvaluation<'a> {
    /// Bind the compatible engine version without evaluating anything.
    pub fn new(version: &'a str) -> Self {
        Self { version }
    }
}
impl JobEvaluation for NumericalEvaluation<'_> {
    fn evaluate(
        &self,
        job: &Value,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, crate::EvaluationFailure> {
        if job["provenance"]["engine_version"] != self.version {
            return Err(crate::EvaluationFailure::Runtime(
                "incompatible engine version".into(),
            ));
        }
        let configuration: Configuration = serde_json::from_value(job["configuration"].clone())
            .map_err(|cause| crate::EvaluationFailure::Runtime(cause.into()))?;
        Workload::new(configuration).controlled(progress)
    }
}

#[cfg(test)]
#[path = "evaluation_tests.rs"]
mod tests;
