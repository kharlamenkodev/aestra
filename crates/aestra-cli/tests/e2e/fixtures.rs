use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

type Failure = Box<dyn Error>;

pub(super) trait CommitResult {
    fn status(&self) -> Result<Option<i32>, Failure>;
}

pub(super) struct CommitMessage<'a> {
    content: &'a str,
}

impl<'a> CommitMessage<'a> {
    pub(super) fn new(content: &'a str) -> Self {
        Self { content }
    }
}

impl CommitResult for CommitMessage<'_> {
    fn status(&self) -> Result<Option<i32>, Failure> {
        let directory = tempfile::Builder::new()
            .prefix("aestra hook project ")
            .tempdir()?;
        let repository = Repository::new(directory.path());
        repository.execute(&["init", "--quiet", "--initial-branch=main"])?;
        let message = directory.path().join("proposed commit message.txt");
        std::fs::write(&message, self.content)?;
        let hook = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.githooks");
        let output = repository.output(&[
            "-c",
            "user.name=Commit Hook Fixture",
            "-c",
            "user.email=commit-hook@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            &format!("core.hooksPath={}", hook.display()),
            "commit",
            "--quiet",
            "--allow-empty",
            "--cleanup=verbatim",
            "--file",
            message
                .to_str()
                .ok_or("temporary message path must be UTF-8")?,
        ])?;
        if output.status.code() != Some(0) {
            eprintln!(
                "commit-msg hook rejected the message: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Ok(output.status.code())
    }
}

trait GitResult {
    fn output(&self, arguments: &[&str]) -> Result<Output, Failure>;
    fn execute(&self, arguments: &[&str]) -> Result<(), Failure>;
}

struct Repository<'a> {
    directory: &'a Path,
}

impl<'a> Repository<'a> {
    fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
}

impl GitResult for Repository<'_> {
    fn output(&self, arguments: &[&str]) -> Result<Output, Failure> {
        Ok(Command::new("git")
            .arg("-C")
            .arg(self.directory)
            .args(arguments)
            .output()?)
    }

    fn execute(&self, arguments: &[&str]) -> Result<(), Failure> {
        let output = self.output(arguments)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "git fixture failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into())
        }
    }
}
