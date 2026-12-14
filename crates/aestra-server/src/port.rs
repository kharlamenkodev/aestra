//! Resolved loopback port: environment variable, runtime configuration file, default.

use std::ffi::OsStr;
use std::path::Path;

use serde::Deserialize;

use crate::Failure;

/// The default loopback port when nothing else selects one.
pub const DEFAULT_PORT: u16 = 8935;

/// The `server.toml` document in the runtime directory.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortFile {
    port: Option<u16>,
}

/// Resolves the service port from the environment, the runtime file, or the default.
pub trait PortResolution {
    fn port(&self) -> Result<u16, Failure>;
}

/// A resolution policy binding an environment value and a configuration file path.
pub struct PortPolicy<'a> {
    env: Option<&'a OsStr>,
    file: &'a Path,
}

impl<'a> PortPolicy<'a> {
    pub fn new(env: Option<&'a OsStr>, file: &'a Path) -> Self {
        Self { env, file }
    }
}

impl PortResolution for PortPolicy<'_> {
    fn port(&self) -> Result<u16, Failure> {
        if let Some(value) = self.env {
            let text = value.to_str().ok_or("AESTRA_PORT must be valid UTF-8")?;
            return text.parse::<u16>().map_err(|_| {
                format!("AESTRA_PORT must be an integer in 0..65536, got {text:?}").into()
            });
        }
        match std::fs::read_to_string(self.file) {
            Ok(text) => {
                let parsed: PortFile = toml::from_str(&text)?;
                Ok(parsed.port.unwrap_or(DEFAULT_PORT))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(DEFAULT_PORT),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    /// A runtime directory fixture binding the optional `server.toml` content.
    struct ConfiguredRuntime<'a> {
        content: Option<&'a str>,
    }

    impl<'a> ConfiguredRuntime<'a> {
        fn new(content: Option<&'a str>) -> Self {
            Self { content }
        }

        fn resolve(&self, env: Option<&OsStr>) -> Result<u16, Failure> {
            let directory = tempfile::tempdir()?;
            let file = directory.path().join("server.toml");
            if let Some(content) = self.content {
                std::fs::write(&file, content)?;
            }
            PortPolicy::new(env, &file).port()
        }
    }

    #[test]
    fn prefers_the_environment_over_the_file() {
        assert_eq!(
            ConfiguredRuntime::new(Some("port = 7777\n"))
                .resolve(Some(OsStr::new("8888")))
                .expect("resolve the port"),
            8888,
            "the environment value must override the configuration file"
        );
    }

    #[test]
    fn falls_back_to_the_default_without_a_file() {
        assert_eq!(
            ConfiguredRuntime::new(None)
                .resolve(None)
                .expect("resolve the port"),
            8935,
            "a missing configuration file must select the default port"
        );
    }

    #[test]
    fn reads_the_port_from_the_configuration_file() {
        assert_eq!(
            ConfiguredRuntime::new(Some("port = 7654\n"))
                .resolve(None)
                .expect("resolve the port"),
            7654,
            "the configuration file must select its declared port"
        );
    }

    #[test]
    fn rejects_a_non_numeric_environment_value() {
        let resolved = ConfiguredRuntime::new(None).resolve(Some(OsStr::new("abc")));
        assert!(
            resolved.is_err(),
            "a non-numeric AESTRA_PORT value must fail resolution, got: {resolved:?}"
        );
    }

    #[test]
    fn rejects_unknown_configuration_keys() {
        let resolved = ConfiguredRuntime::new(Some("ports = 1\n")).resolve(None);
        assert!(
            resolved.is_err(),
            "an unknown configuration key must fail resolution, got: {resolved:?}"
        );
    }
}
