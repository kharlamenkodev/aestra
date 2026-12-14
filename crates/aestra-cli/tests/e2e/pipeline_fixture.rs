use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

type Failure = Box<dyn Error>;

pub(super) trait PipelineResult {
    fn status(&self) -> Result<Option<i32>, Failure>;
    fn stages(&self) -> Result<Vec<String>, Failure>;
}

pub(super) struct LocalPipeline<'a> {
    failure: Option<&'a str>,
}

impl<'a> LocalPipeline<'a> {
    pub(super) fn new(failure: Option<&'a str>) -> Self {
        Self { failure }
    }

    fn invocation(&self) -> Result<(Output, Vec<String>), Failure> {
        let directory = tempfile::Builder::new()
            .prefix("aestra pipeline ")
            .tempdir()?;
        let executable = directory.path().join("mise");
        std::fs::write(
            &executable,
            "#!/bin/sh\nset -eu\nprintf '%s\\n' \"$2\" >> \"$AESTRA_TEST_TRACE\"\nif [ \"${AESTRA_TEST_FAIL_STAGE+x}\" = x ] && [ \"$2\" = \"$AESTRA_TEST_FAIL_STAGE\" ]; then exit 23; fi\n",
        )?;
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755))?;
        let trace = directory.path().join("stages.txt");
        let original_path =
            std::env::var_os("PATH").ok_or("PATH is required by the process fixture")?;
        let path = std::env::join_paths(
            std::iter::once(directory.path().to_path_buf())
                .chain(std::env::split_paths(&original_path)),
        )?;
        let mut process = Command::new("sh");
        process
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.config/ci/pipeline.sh"))
            .current_dir(directory.path())
            .env("PATH", path)
            .env("AESTRA_TEST_TRACE", &trace)
            .env_remove("AESTRA_TEST_FAIL_STAGE");
        if let Some(stage) = self.failure {
            process.env("AESTRA_TEST_FAIL_STAGE", stage);
        }
        let output = process.output()?;
        let stages = std::fs::read_to_string(trace)?
            .lines()
            .map(str::to_owned)
            .collect();
        Ok((output, stages))
    }
}

impl PipelineResult for LocalPipeline<'_> {
    fn status(&self) -> Result<Option<i32>, Failure> {
        Ok(self.invocation()?.0.status.code())
    }

    fn stages(&self) -> Result<Vec<String>, Failure> {
        Ok(self.invocation()?.1)
    }
}
