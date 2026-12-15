use crate::Failure;
use crate::result_writer::{CsvResultWriter, ResultWriter};
use crate::scenario::{ParsedScenarios, ScenarioCatalog};
use crate::workload::{
    Configuration, CooperativeEvaluation, TimelineEvaluation, TimelineWorkload, Workload,
};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

/// A cooperative boundary checked immediately before each evaluation point.
pub trait EvaluationProgress {
    /// Publish the count of fully completed evaluation points (at most the
    /// admitted total) and permit the next point. For a timeline job the
    /// count is completed ticks, never rows or UEs; repeated calls with an
    /// equal count are valid cancellation polls within one tick and must
    /// still observe cancellation and server-stop state.
    /// A false response forbids the next point (the next UE evaluation);
    /// a point already permitted may finish.
    /// A collaborator failure is an operational failure: it propagates
    /// without continued evaluation and is never a cancellation success.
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
    /// for a timeline job, receiving the one job-owned `.csv` result written one row per
    /// evaluated (tick, ue_id, direction) observation in canonical order. A timeline job is evaluated
    /// from the shared parsed in-memory frames selected by its recorded `scenario_id`; a
    /// record without a resolvable scenario identity is a damaged record and fails without
    /// opening any file.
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
    scenarios: Arc<ParsedScenarios>,
    writer: Arc<dyn ResultWriter>,
}
impl<'a> NumericalEvaluation<'a> {
    /// Bind the compatible engine version and the bundled scenarios, parsing
    /// the committed catalog TOML once into this evaluator's own immutable set.
    pub fn bundled(version: &'a str) -> Result<Self, Failure> {
        Ok(Self::with_scenarios(
            version,
            ScenarioCatalog::bundled().parse()?,
            Arc::new(CsvResultWriter),
        ))
    }

    /// Bind an already-parsed scenario set shared with the routing layer, so
    /// a scenario job and its launch route read the same parsed definitions,
    /// together with the result writer publishing this evaluator's job results.
    pub(crate) fn with_scenarios(
        version: &'a str,
        scenarios: Arc<ParsedScenarios>,
        writer: Arc<dyn ResultWriter>,
    ) -> Self {
        Self {
            version,
            scenarios,
            writer,
        }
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
            let csv_path = directory.join(format!("{id}.csv"));
            let writer: &dyn ResultWriter = self.writer.as_ref();
            let scenario_id = job["scenario_id"].as_str().ok_or_else(|| {
                crate::EvaluationFailure::Runtime(
                    "timeline job record has no scenario identity".into(),
                )
            })?;
            let scenario = self.scenarios.definition(scenario_id).ok_or_else(|| {
                crate::EvaluationFailure::Runtime("unknown scenario id in job record".into())
            })?;
            return TimelineWorkload::new(input).controlled(
                &crate::workload::TimelineExecution::new(
                    scenario_id,
                    writer,
                    &csv_path,
                    &job["provenance"],
                    &job["configuration"],
                ),
                scenario,
                progress,
            );
        }
        Workload::new(configuration).controlled(progress)
    }
}

#[cfg(test)]
#[path = "evaluation_tests.rs"]
mod tests;
