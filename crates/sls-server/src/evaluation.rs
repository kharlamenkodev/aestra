use crate::Failure;
use crate::result_store::ResultStore;
use crate::tick_store::TickStore;
use crate::workload::{
    Configuration, CooperativeEvaluation, TimelineEvaluation, TimelineWorkload, Workload,
};
use serde_json::Value;
use std::path::Path;

/// A cooperative boundary after exactly this many successful evaluation points.
pub trait EvaluationProgress {
    /// Publish monotonic completed points (at most the admitted total) and permit the next point.
    /// A false response forbids another point; a point already permitted may finish.
    /// Boundary failures are runtime faults and must propagate without continued evaluation.
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure>;
}

/// The complete scientific result or an explicitly interrupted evaluation.
#[derive(Debug)]
pub enum EvaluationOutcome {
    /// All points evaluated; terminal publication still arbitrates cancellation.
    Complete(Value),
    /// No partial scientific result is available.
    Cancelled,
}

/// An owned evaluator used by the single server worker, independently of HTTP.
pub trait JobEvaluation: Send + Sync {
    /// Evaluate the immutable admitted snapshot, cooperating at each point boundary.
    /// `directory` is the project-local job storage holding the admitted job record and,
    /// for timeline scenarios, the job-owned `.ticks` store opened by the workload and
    /// the `.result` store receiving one appended row per evaluated tick.
    /// Complete requires every point and final progress; cancelled exposes no partial table.
    /// Runtime failures terminate the boot. Other failures terminate this job and release the queue.
    /// An unwinding evaluator must release its owned resources and remain usable for the next job;
    /// its panic becomes worker_panicked, with the panic hook retaining the original diagnostic.
    fn evaluate(
        &self,
        job: &Value,
        directory: &Path,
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
        directory: &Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, crate::EvaluationFailure> {
        if job["provenance"]["engine_version"] != self.version {
            return Err(crate::EvaluationFailure::Runtime(
                "incompatible engine version".into(),
            ));
        }
        let configuration: Configuration = serde_json::from_value(job["configuration"].clone())
            .map_err(|cause| crate::EvaluationFailure::Runtime(cause.into()))?;
        let id = job["id"]
            .as_str()
            .ok_or_else(|| crate::EvaluationFailure::Runtime("admitted job ID missing".into()))?;
        if let Configuration::Timeline(input) = &configuration {
            let store_path = directory.join(format!("{id}.ticks"));
            let store = TickStore::new(&store_path);
            let result_path = directory.join(format!("{id}.result"));
            let results = ResultStore::new(&result_path);
            return TimelineWorkload::new(input).controlled(&store, &results, progress);
        }
        Workload::new(configuration).controlled(progress)
    }
}

#[cfg(test)]
#[path = "evaluation_tests.rs"]
mod tests;
