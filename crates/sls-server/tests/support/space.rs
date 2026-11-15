use sls_server::Failure;

pub(crate) trait TemporaryStorage {
    fn directory(&self) -> Result<tempfile::TempDir, Failure>;
}

pub(crate) struct RuntimeSpace<'a> {
    prefix: &'a str,
}

impl<'a> RuntimeSpace<'a> {
    pub(crate) fn new(prefix: &'a str) -> Self {
        Self { prefix }
    }
}

impl TemporaryStorage for RuntimeSpace<'_> {
    fn directory(&self) -> Result<tempfile::TempDir, Failure> {
        let mut builder = tempfile::Builder::new();
        builder.prefix(self.prefix);
        Ok(match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
            Some(root) => builder.tempdir_in(root)?,
            None => builder.tempdir()?,
        })
    }
}
