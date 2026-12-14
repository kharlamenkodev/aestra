use std::error::Error;
use std::process::{Command, Output};

type Failure = Box<dyn Error>;

pub(super) trait ProcessObservation {
    fn exit_code(&self) -> Result<Option<i32>, Failure>;
    fn stdout(&self) -> Result<String, Failure>;
    fn stderr(&self) -> Result<String, Failure>;
    fn remaining_entries(&self) -> Result<usize, Failure>;
}

pub(super) struct Invocation<'a> {
    arguments: &'a [&'a str],
}

impl<'a> Invocation<'a> {
    pub(super) fn new(arguments: &'a [&'a str]) -> Self {
        Self { arguments }
    }

    fn execution(&self) -> Result<(Output, usize), Failure> {
        let project = tempfile::Builder::new()
            .prefix("aestra e2e project ")
            .tempdir()?;
        let output = Command::new(env!("CARGO_BIN_EXE_aestra"))
            .args(self.arguments)
            .current_dir(project.path())
            .output()?;
        let entries = std::fs::read_dir(project.path())?
            .collect::<Result<Vec<_>, _>>()?
            .len();
        Ok((output, entries))
    }
}

impl ProcessObservation for Invocation<'_> {
    fn exit_code(&self) -> Result<Option<i32>, Failure> {
        Ok(self.execution()?.0.status.code())
    }

    fn stdout(&self) -> Result<String, Failure> {
        Ok(String::from_utf8(self.execution()?.0.stdout)?)
    }

    fn stderr(&self) -> Result<String, Failure> {
        Ok(String::from_utf8(self.execution()?.0.stderr)?)
    }

    fn remaining_entries(&self) -> Result<usize, Failure> {
        Ok(self.execution()?.1)
    }
}
