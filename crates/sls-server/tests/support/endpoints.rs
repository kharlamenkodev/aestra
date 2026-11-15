use super::{Boot, OwnedServer, Readiness};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient, HttpService, Service};
use std::sync::mpsc;

pub trait EndpointObservation {
    fn admission(&self) -> Result<(u16, Value), Failure>;
    fn terminal(&self) -> Result<Value, Failure>;
    fn result(&self) -> Result<Value, Failure>;
    fn replay(&self) -> Result<Value, Failure>;
}
pub struct EndpointCase {
    configuration: Value,
}
impl EndpointCase {
    pub fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    fn submission(&self) -> Result<SubmittedJob, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread =
            std::thread::spawn(move || HttpService::new(&path).serve(&mut Readiness::new(sender)));
        let server = OwnedServer::new(runtime, thread, receiver);
        let client = HttpClient::new(server.record()?.port);
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{id}/jobs");
        let admission = client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        Ok(SubmittedJob::new(server, project, client, path, admission))
    }
}
impl EndpointObservation for EndpointCase {
    fn admission(&self) -> Result<(u16, Value), Failure> {
        Ok(self.submission()?.admission)
    }
    fn terminal(&self) -> Result<Value, Failure> {
        self.submission()?.terminal()
    }
    fn result(&self) -> Result<Value, Failure> {
        self.submission()?.result()
    }
    fn replay(&self) -> Result<Value, Failure> {
        let submitted = self.submission()?;
        let (_, first) = &submitted.admission;
        let (_, second) = submitted.client.exchange(
            "POST",
            &submitted.path,
            Some(&json!({"configuration":first["configuration"]})),
        )?;
        let id = second["id"].as_str().ok_or("replayed ID missing")?;
        let (_, repeated) =
            submitted
                .client
                .exchange("GET", &format!("{}/{id}", submitted.path), None)?;
        let terminal = submitted.terminal()?;
        Ok(
            json!({"snapshot":first["configuration"] == terminal["configuration"],
            "provenance":first["provenance"] == terminal["provenance"],
            "replayed_configuration":terminal["configuration"] == repeated["configuration"],
            "replayed_provenance":terminal["provenance"] == repeated["provenance"],
            "replayed_result":terminal["result"] == repeated["result"]}),
        )
    }
}
struct SubmittedJob {
    _server: OwnedServer,
    _project: tempfile::TempDir,
    client: HttpClient,
    path: String,
    admission: (u16, Value),
}
impl SubmittedJob {
    fn new(
        server: OwnedServer,
        project: tempfile::TempDir,
        client: HttpClient,
        path: String,
        admission: (u16, Value),
    ) -> Self {
        Self {
            _server: server,
            _project: project,
            client,
            path,
            admission,
        }
    }
    fn terminal(&self) -> Result<Value, Failure> {
        let id = self.admission.1["id"]
            .as_str()
            .ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}", self.path), None)?
            .1)
    }
    fn result(&self) -> Result<Value, Failure> {
        let id = self.admission.1["id"]
            .as_str()
            .ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}/result", self.path), None)?
            .1)
    }
}
