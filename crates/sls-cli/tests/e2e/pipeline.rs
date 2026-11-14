use super::pipeline_fixture::{LocalPipeline, PipelineResult};

#[test]
fn succeeds_when_every_stage_passes() {
    assert_eq!(
        LocalPipeline::new(None)
            .status()
            .expect("run isolated pipeline"),
        Some(0),
        "the pipeline must succeed when every child stage passes",
    );
}

#[test]
fn propagates_a_failed_stage_status() {
    assert_eq!(
        LocalPipeline::new(Some("clippy"))
            .status()
            .expect("run isolated pipeline"),
        Some(23),
        "a child failure must make the pipeline return a nonzero status",
    );
}

#[test]
fn stops_before_stages_after_a_failure() {
    assert_eq!(
        LocalPipeline::new(Some("fmt:check"))
            .stages()
            .expect("observe stage scheduling"),
        vec!["ci:preflight", "fmt:check"],
        "the pipeline must not run any stage after formatting fails",
    );
}

#[test]
fn collects_coverage_before_verifying_artifacts() {
    assert_eq!(
        LocalPipeline::new(None)
            .stages()
            .expect("observe stage scheduling")
            .into_iter()
            .rev()
            .take(2)
            .collect::<Vec<_>>(),
        vec!["ci:artifacts", "coverage"],
        "successful completion must include coverage followed by artifact verification",
    );
}
