use aestra_server::Failure;
use std::os::unix::fs::PermissionsExt;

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
        // A runtime directory must be private (0700); the default 0o777
        // inherits the umask, which on some hosts leaves group/other bits.
        builder.permissions(std::fs::Permissions::from_mode(0o700));
        let directory = match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
            Some(root) => builder.tempdir_in(root)?,
            None => builder.tempdir()?,
        };
        std::fs::write(directory.path().join("server.toml"), "port = 0\n")?;
        Ok(directory)
    }
}
