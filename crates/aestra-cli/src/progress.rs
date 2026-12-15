use crate::client::{Job, JobState};
use crate::output::Report;
use aestra_server::Failure;
use indicatif::{HumanDuration, ProgressBar, ProgressState, ProgressStyle};

/// A followed job's progress on its selected output boundary.
pub(crate) trait Progress {
    /// Draw the observed lifecycle state without changing the job's progress.
    fn report(&self, job: &Job) -> Result<(), Failure>;
}

/// One terminal panel and its plain text fallback, owned by an attachment.
/// Indicatif owns the terminal's mutable cursor and drawing state.
pub(crate) struct JobPanel<'a> {
    bar: &'a ProgressBar,
    fallback: &'a dyn Report,
}

impl<'a> JobPanel<'a> {
    /// Bind the display resource and fallback without drawing or parsing a style.
    pub(crate) fn new(bar: &'a ProgressBar, fallback: &'a dyn Report) -> Self {
        Self { bar, fallback }
    }
}

impl Progress for JobPanel<'_> {
    fn report(&self, job: &Job) -> Result<(), Failure> {
        if self.bar.is_hidden() {
            return match job.state {
                JobState::Queued | JobState::Running if job.total > 0 => self
                    .fallback
                    .report(&format!("{} / {} points", job.completed, job.total)),
                _ => Ok(()),
            };
        }
        let fresh = self.bar.message() != job.state.to_string();
        let progress = if job.total == 0 {
            "{human_pos} ticks completed"
        } else {
            "{bar:24.cyan/dim} {percent:>3}%  {human_pos}/{human_len} ticks"
        };
        let timing = match job.state {
            JobState::Queued => "elapsed {elapsed}  ETA waiting",
            JobState::Running => "elapsed {elapsed}  ETA {remaining}",
            JobState::Succeeded | JobState::Failed | JobState::Cancelled => "elapsed {elapsed}",
        };
        let template = format!("{{prefix}}  {{msg}}\n{progress}\n{timing}");
        self.bar.set_style(
            ProgressStyle::with_template(&template)?
                .progress_chars("█░")
                .with_key(
                    "remaining",
                    |state: &ProgressState, output: &mut dyn std::fmt::Write| {
                        if state.per_sec() > 0.0 && state.len().is_some_and(|total| total > 0) {
                            let _ = write!(output, "~{:#}", HumanDuration(state.eta()));
                        } else {
                            let _ = output.write_str("—");
                        }
                    },
                ),
        );
        let identity = match &job.label {
            Some(label) => format!("job {} · {label}", job.id),
            None => format!("job {}", job.id),
        };
        self.bar.set_prefix(identity);
        self.bar.set_length(job.total);
        self.bar.set_position(job.completed);
        self.bar.set_message(job.state.to_string());
        if fresh || job.state == JobState::Queued {
            self.bar.reset_eta();
        }
        match job.state {
            JobState::Queued | JobState::Running => self.bar.force_draw(),
            JobState::Succeeded | JobState::Failed | JobState::Cancelled => self.bar.abandon(),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{JobPanel, Progress};
    use crate::client::{Job, JobState};
    use crate::output::Silent;
    use aestra_server::Failure;
    use indicatif::{InMemoryTerm, ProgressBar, ProgressDrawTarget};

    trait ScreenObservation {
        fn contents(&self) -> Result<String, Failure>;
    }

    struct PanelScreen<'a> {
        snapshots: &'a [(JobState, u64, u64)],
        label: Option<&'a str>,
    }

    impl<'a> PanelScreen<'a> {
        fn new(snapshots: &'a [(JobState, u64, u64)], label: Option<&'a str>) -> Self {
            Self { snapshots, label }
        }
    }

    impl ScreenObservation for PanelScreen<'_> {
        fn contents(&self) -> Result<String, Failure> {
            let screen = InMemoryTerm::new(12, 96);
            let bar = ProgressBar::with_draw_target(
                None,
                ProgressDrawTarget::term_like(Box::new(screen.clone())),
            );
            let panel = JobPanel::new(&bar, &Silent);
            for &(state, completed, total) in self.snapshots {
                panel.report(&Job {
                    id: "7c9e6679".to_owned(),
                    state,
                    completed,
                    total,
                    error: None,
                    created_at: "2026-12-01T10:15:30Z".to_owned(),
                    started_at: None,
                    finished_at: None,
                    label: self.label.map(str::to_owned),
                    record: serde_json::json!({}),
                })?;
            }
            Ok(screen.contents())
        }
    }

    #[test]
    fn renders_the_job_identity_and_completed_ticks() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Running, 3, 12)], Some("Two UE"))
                .contents()
                .expect("draw the running job")
                .lines()
                .take(2)
                .collect::<Vec<_>>(),
            vec![
                "job 7c9e6679 · Two UE  running",
                "██████░░░░░░░░░░░░░░░░░░  25%  3/12 ticks",
            ],
            "the panel must identify the job and count ticks rather than UE observations",
        );
    }

    #[test]
    fn replaces_the_previous_snapshot_in_place() {
        assert_eq!(
            PanelScreen::new(
                &[(JobState::Queued, 0, 12), (JobState::Running, 3, 12)],
                Some("Two UE"),
            )
            .contents()
            .expect("redraw the running job")
            .lines()
            .take(2)
            .collect::<Vec<_>>(),
            vec![
                "job 7c9e6679 · Two UE  running",
                "██████░░░░░░░░░░░░░░░░░░  25%  3/12 ticks",
            ],
            "a status change must replace the queued panel instead of appending another panel",
        );
    }

    #[test]
    fn preserves_partial_progress_after_failure() {
        assert_eq!(
            PanelScreen::new(
                &[(JobState::Running, 3, 12), (JobState::Failed, 4, 12)],
                Some("Two UE"),
            )
            .contents()
            .expect("draw the failed job")
            .lines()
            .take(2)
            .collect::<Vec<_>>(),
            vec![
                "job 7c9e6679 · Two UE  failed",
                "████████░░░░░░░░░░░░░░░░  33%  4/12 ticks",
            ],
            "failure must leave the completed count intact rather than filling the bar",
        );
    }

    #[test]
    fn preserves_partial_progress_after_cancellation() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Cancelled, 2, 12)], Some("Two UE"))
                .contents()
                .expect("draw the cancelled job")
                .lines()
                .take(2)
                .collect::<Vec<_>>(),
            vec![
                "job 7c9e6679 · Two UE  cancelled",
                "████░░░░░░░░░░░░░░░░░░░░  17%  2/12 ticks",
            ],
            "cancellation must retain its observed progress and terminal state",
        );
    }

    #[test]
    fn retains_the_succeeded_panel_at_completion() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Succeeded, 12, 12)], Some("Two UE"))
                .contents()
                .expect("draw the succeeded job")
                .lines()
                .take(2)
                .collect::<Vec<_>>(),
            vec![
                "job 7c9e6679 · Two UE  succeeded",
                "████████████████████████ 100%  12/12 ticks",
            ],
            "the final panel must show the served success and completed tick count",
        );
    }

    #[test]
    fn avoids_an_eta_while_the_job_is_queued() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Queued, 0, 12)], Some("Two UE"))
                .contents()
                .expect("draw the queued job")
                .split("ETA ")
                .last(),
            Some("waiting"),
            "queued time must not produce an estimated simulation completion time",
        );
    }

    #[test]
    fn withholds_the_eta_until_progress_can_be_measured() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Running, 9, 12)], Some("Two UE"))
                .contents()
                .expect("attach to a running job")
                .split("ETA ")
                .last(),
            Some("—"),
            "ticks completed before attachment must not create a fabricated initial ETA",
        );
    }

    #[test]
    fn marks_the_remaining_time_as_an_estimate_after_progress() {
        assert_eq!(
            PanelScreen::new(
                &[(JobState::Running, 3, 12), (JobState::Running, 9, 12)],
                Some("Two UE"),
            )
            .contents()
            .expect("observe progress after attachment")
            .split("ETA ")
            .last()
            .and_then(|remaining| remaining.chars().next()),
            Some('~'),
            "newly observed ticks must produce an explicitly estimated remaining time",
        );
    }

    #[test]
    fn avoids_a_percentage_without_a_known_total() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Running, 0, 0)], Some("Two UE"))
                .contents()
                .expect("draw a job without a known total")
                .lines()
                .nth(1),
            Some("0 ticks completed"),
            "a missing total must not be presented as a fully completed simulation",
        );
    }

    #[test]
    fn identifies_a_job_without_a_scenario_label() {
        assert_eq!(
            PanelScreen::new(&[(JobState::Running, 3, 12)], None)
                .contents()
                .expect("draw a job without a scenario label")
                .lines()
                .next(),
            Some("job 7c9e6679  running"),
            "a label-free record must still identify its job without a placeholder label",
        );
    }
}
