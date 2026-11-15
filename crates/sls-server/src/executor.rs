use crate::jobs::{JobLifecycle, JobState};
use crate::{EvaluationFailure, EvaluationProgress, Failure, JobEvaluation};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

pub(crate) trait Queue {
    fn enqueue(&self, id: String) -> Result<(), Failure>;
    fn healthy(&self) -> Result<(), Failure>;
}

pub(crate) struct WorkerSession {
    admissions: Option<mpsc::Sender<String>>,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    failure: mpsc::Receiver<Failure>,
}
impl WorkerSession {
    pub(crate) fn new(
        admissions: mpsc::Sender<String>,
        stop: mpsc::Sender<()>,
        thread: JoinHandle<()>,
        failure: mpsc::Receiver<Failure>,
    ) -> Self {
        Self {
            admissions: Some(admissions),
            stop: Some(stop),
            thread: Some(thread),
            failure,
        }
    }
}
impl Queue for WorkerSession {
    fn enqueue(&self, id: String) -> Result<(), Failure> {
        self.admissions
            .as_ref()
            .ok_or("worker admission closed")?
            .send(id)?;
        Ok(())
    }
    fn healthy(&self) -> Result<(), Failure> {
        match self.failure.try_recv() {
            Ok(cause) => Err(cause),
            Err(mpsc::TryRecvError::Empty) => Ok(()),
            Err(mpsc::TryRecvError::Disconnected) => Err("worker stopped unexpectedly".into()),
        }
    }
}
impl Drop for WorkerSession {
    fn drop(&mut self) {
        self.stop.take();
        self.admissions.take();
        if let Some(thread) = self.thread.take() {
            match thread.join() {
                Ok(()) => {}
                Err(_) => eprintln!("worker teardown: unexpected thread panic"),
            }
        }
    }
}

pub(crate) trait WorkerLifetime {
    fn launch(&self) -> Result<WorkerSession, Failure>;
}
pub(crate) struct Worker<'a> {
    directory: &'a Path,
    evaluation: Arc<dyn JobEvaluation>,
}
impl<'a> Worker<'a> {
    pub(crate) fn new(directory: &'a Path, evaluation: Arc<dyn JobEvaluation>) -> Self {
        Self {
            directory,
            evaluation,
        }
    }
}
impl WorkerLifetime for Worker<'_> {
    fn launch(&self) -> Result<WorkerSession, Failure> {
        let (sender, receiver) = mpsc::channel();
        let (stop, stopping) = mpsc::channel();
        let (fault, failure) = mpsc::channel();
        let directory = self.directory.to_owned();
        let evaluation = Arc::clone(&self.evaluation);
        let thread = std::thread::Builder::new()
            .name("sls-evaluation".into())
            .spawn(move || {
                if let Err(cause) =
                    WorkerInbox::new(directory, receiver, stopping, evaluation).execute()
                    && let Err(undelivered) = fault.send(cause)
                {
                    eprintln!("worker teardown: {}", undelivered.0);
                }
            })?;
        Ok(WorkerSession::new(sender, stop, thread, failure))
    }
}
trait WorkerExecution {
    fn execute(&self) -> Result<(), Failure>;
}
struct WorkerInbox {
    directory: PathBuf,
    admissions: mpsc::Receiver<String>,
    stopping: mpsc::Receiver<()>,
    evaluation: Arc<dyn JobEvaluation>,
}
impl WorkerInbox {
    fn new(
        directory: PathBuf,
        admissions: mpsc::Receiver<String>,
        stopping: mpsc::Receiver<()>,
        evaluation: Arc<dyn JobEvaluation>,
    ) -> Self {
        Self {
            directory,
            admissions,
            stopping,
            evaluation,
        }
    }
}
impl WorkerExecution for WorkerInbox {
    fn execute(&self) -> Result<(), Failure> {
        for id in &self.admissions {
            if !matches!(self.stopping.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return Ok(());
            }
            let jobs = JobState::new(&self.directory);
            if let Some(job) = jobs.start(&id)? {
                let progress = JobBoundary::new(&self.directory, &id, &self.stopping);
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.evaluation.evaluate(&job, &progress)
                }))
                .unwrap_or(Err(EvaluationFailure::Panicked));
                if let Err(EvaluationFailure::Runtime(cause)) = outcome {
                    return Err(cause);
                }
                jobs.finish(&id, outcome)?;
            }
        }
        Ok(())
    }
}
struct JobBoundary<'a> {
    directory: &'a Path,
    id: &'a str,
    stopping: &'a mpsc::Receiver<()>,
}
impl<'a> JobBoundary<'a> {
    fn new(directory: &'a Path, id: &'a str, stopping: &'a mpsc::Receiver<()>) -> Self {
        Self {
            directory,
            id,
            stopping,
        }
    }
}
impl EvaluationProgress for JobBoundary<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        let proceed = JobState::new(self.directory).checkpoint(self.id, completed)?;
        Ok(proceed && matches!(self.stopping.try_recv(), Err(mpsc::TryRecvError::Empty)))
    }
}
