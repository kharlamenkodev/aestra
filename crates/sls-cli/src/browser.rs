//! Opens the default browser at the Aestra UI address.

use std::process::Command;

use sls_server::Failure;

/// Opens a URL in the user's default browser.
pub trait BrowserOpening {
    fn open(&self, url: &str) -> Result<(), Failure>;
}

/// The platform browser opener; never waits for the browser process.
pub struct SystemBrowser {
    os: &'static str,
}

impl SystemBrowser {
    /// Bind the opener for the running platform.
    pub fn new() -> Self {
        Self {
            os: std::env::consts::OS,
        }
    }
}

impl Default for SystemBrowser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl SystemBrowser {
    fn on(os: &'static str) -> Self {
        Self { os }
    }
}

impl BrowserOpening for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), Failure> {
        let (program, arguments) = opener(self.os, url);
        Command::new(program)
            .args(arguments)
            .spawn()
            .map_err(|error| -> Failure {
                format!("cannot open the browser via {program}: {error}").into()
            })?;
        Ok(())
    }
}

fn opener<'a>(os: &str, url: &'a str) -> (&'static str, Vec<&'a str>) {
    match os {
        "macos" => ("open", vec![url]),
        "windows" => ("cmd", vec!["/C", "start", "", url]),
        _ => ("xdg-open", vec![url]),
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserOpening, SystemBrowser, opener};

    #[test]
    fn selects_the_opener_command_for_each_platform() {
        assert_eq!(
            [
                opener("macos", "http://localhost:8080"),
                opener("windows", "http://localhost:8080"),
                opener("linux", "http://localhost:8080"),
            ],
            [
                ("open", vec!["http://localhost:8080"]),
                ("cmd", vec!["/C", "start", "", "http://localhost:8080"]),
                ("xdg-open", vec!["http://localhost:8080"]),
            ],
            "every platform must receive its documented opener command with the URL"
        );
    }

    #[test]
    fn reports_a_missing_opener_as_a_readable_error() {
        let foreign = if cfg!(windows) { "macos" } else { "windows" };
        let error = SystemBrowser::on(foreign)
            .open("http://localhost:8080")
            .expect_err("the foreign opener must fail to spawn");
        assert!(
            error.to_string().starts_with("cannot open the browser via"),
            "the failure must name the opener program: {error}"
        );
    }
}
