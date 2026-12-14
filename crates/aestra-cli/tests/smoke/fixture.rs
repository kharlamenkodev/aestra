use std::error::Error;
use std::process::{Command, Output};

type Failure = Box<dyn Error>;

pub(super) trait ProcessObservation {
    fn exit_code(&self) -> Result<Option<i32>, Failure>;
    fn reply(&self) -> Result<(Option<i32>, String), Failure>;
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
            .prefix("aestra smoke project ")
            .tempdir()?;
        let runtime = project.path().join("runtime");
        let output = Command::new(env!("CARGO_BIN_EXE_aestra"))
            .args(self.arguments)
            .env("AESTRA_RUNTIME_DIR", &runtime)
            .env("AESTRA_PORT", "0")
            .env_remove("HOME")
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

    fn reply(&self) -> Result<(Option<i32>, String), Failure> {
        let output = self.execution()?.0;
        Ok((
            output.status.code(),
            String::from_utf8(output.stdout)?.trim().to_owned(),
        ))
    }

    fn remaining_entries(&self) -> Result<usize, Failure> {
        Ok(self.execution()?.1)
    }
}
