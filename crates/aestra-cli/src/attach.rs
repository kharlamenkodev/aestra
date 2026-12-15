use crate::client::{Job, JobState, Jobs};
use crate::output::Report;
use crate::progress::{JobPanel, Progress};
use aestra_server::Failure;
use indicatif::{ProgressBar, ProgressDrawTarget};
use std::time::Duration;

/// Attach contract: follow an admitted or existing job to its terminal state.
pub trait Attachment {
    /// Poll until the job is terminal, reporting progress, and return the
    /// terminal job record.
    fn terminal(&self) -> Result<Job, Failure>;
}

/// A job followed through the loopback service until it reaches a terminal
/// state, shared by `run` (attach mode) and `wait`.
pub struct Polling<'a> {
    jobs: &'a dyn Jobs,
    project: &'a str,
    job: &'a str,
    progress: &'a dyn Report,
    interval: Duration,
}

impl<'a> Polling<'a> {
    /// Bind the job source, the followed job, the progress boundary, and the
    /// pause between polls without contacting the service.
    pub fn new(
        jobs: &'a dyn Jobs,
        project: &'a str,
        job: &'a str,
        progress: &'a dyn Report,
        interval: Duration,
    ) -> Self {
        Self {
            jobs,
            project,
            job,
            progress,
            interval,
        }
    }
}

impl Attachment for Polling<'_> {
    fn terminal(&self) -> Result<Job, Failure> {
        let target = if self.progress.interactive() {
            ProgressDrawTarget::stderr()
        } else {
            ProgressDrawTarget::hidden()
        };
        let bar = ProgressBar::with_draw_target(None, target);
        let panel = JobPanel::new(&bar, self.progress);
        loop {
            let job = self.jobs.job(self.project, self.job)?;
            panel.report(&job)?;
            match job.state {
                JobState::Succeeded | JobState::Failed | JobState::Cancelled => return Ok(job),
                JobState::Queued | JobState::Running => {
                    std::thread::sleep(self.interval);
                }
            }
        }
    }
}
