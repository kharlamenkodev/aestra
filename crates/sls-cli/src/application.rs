use crate::Action;
use crate::browser::{BrowserOpening, SystemBrowser};
use sls_server::{
    Exchange, Failure, HttpClient, HttpService, LocalService, OfflinePlot, Plot, Service,
    ServiceLocation,
};
use std::path::PathBuf;

/// Executable behavior after argument parsing.
pub trait Execution {
    /// Run the browser surface, an explicit server lifecycle operation, or an
    /// offline plot.
    fn execute(&self) -> Result<(), Failure>;
}

/// A command bound to the user's selected project and service location.
pub struct Application {
    action: Action,
    runtime: PathBuf,
    home: Option<PathBuf>,
    executable: PathBuf,
}

impl Application {
    /// Bind parsed arguments and selected paths without starting resources.
    pub fn new(
        action: Action,
        runtime: PathBuf,
        home: Option<PathBuf>,
        executable: PathBuf,
    ) -> Self {
        Self {
            action,
            runtime,
            home,
            executable,
        }
    }
}

impl Execution for Application {
    fn execute(&self) -> Result<(), Failure> {
        let location = LocalService::new(&self.runtime, &self.executable);
        match &self.action {
            Action::Serve => HttpService::with_port(
                &self.runtime,
                std::env::var_os("SLS_PORT"),
                &sls_ui::StaticAssets,
                self.home
                    .as_deref()
                    .ok_or("HOME must be set to serve the file listing")?,
            )
            .serve(&mut std::io::stdout()),
            Action::Shutdown => {
                let record = location.current()?;
                let (status, body) = HttpClient::new(record.port).exchange(
                    "POST",
                    "/v1/server/shutdown",
                    Some(&serde_json::json!({})),
                )?;
                if status != 202 {
                    return Err(format!("shutdown failed ({status}): {body}").into());
                }
                println!("Server {} shutting down", record.server_id);
                Ok(())
            }
            Action::Ui => {
                let record = location.connect()?;
                let url = format!("http://localhost:{}", record.port);
                println!("SLS UI: {url}");
                SystemBrowser::new().open(&url)
            }
            Action::Plot {
                job,
                spec,
                project,
                format,
                output,
            } => OfflinePlot::new(project, job, spec, *format, output).render(),
        }
    }
}
