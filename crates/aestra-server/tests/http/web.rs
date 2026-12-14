//! API-only routing rejects retired browser pages and resources.
use crate::support::resources::{Boot, OwnedServer, Readiness};
use crate::support::space::{RuntimeSpace, TemporaryStorage};
use aestra_server::{Failure, HttpService, Service};
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;

struct RouteResponse<'a> {
    path: &'a str,
}
impl<'a> RouteResponse<'a> {
    fn new(path: &'a str) -> Self {
        Self { path }
    }
    fn observe(&self) -> Result<Value, Failure> {
        let runtime = RuntimeSpace::new("API-only runtime ").directory()?;
        let service_path = runtime.path().to_owned();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            HttpService::new(&service_path, &home_path).serve(&mut Readiness::new(sender))
        });
        let server = OwnedServer::new(runtime, home, thread, receiver);
        let record = server.record()?;
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(format!("http://127.0.0.1:{}{}", record.port, self.path))
            .call()?;
        let status = response.status().as_u16();
        let media = response
            .headers()
            .get("Content-Type")
            .ok_or("response content type missing")?
            .to_str()?
            .to_owned();
        let body: Value = response.body_mut().read_json()?;
        Ok(json!({"status":status,"media":media,"code":body["code"]}))
    }
}

#[test]
fn rejects_the_removed_browser_entry_page() {
    assert_eq!(
        RouteResponse::new("/")
            .observe()
            .expect("query former web root"),
        json!({"status":404,"media":"application/problem+json","code":"route_not_found"}),
        "the API-only server must reject the former browser entry page",
    );
}

#[test]
fn rejects_removed_assets_without_a_page_fallback() {
    assert_eq!(
        [
            "/index.html",
            "/assets/index-DNqerpXm.js",
            "/aestra-favicon.svg",
            "/../Cargo.toml"
        ]
        .map(|path| RouteResponse::new(path)
            .observe()
            .expect("query retired asset")),
        std::array::from_fn::<_, 4, _>(
            |_| json!({"status":404,"media":"application/problem+json","code":"route_not_found"})
        ),
        "retired pages, assets, and traversal paths must all return the structured route problem",
    );
}

#[test]
fn keeps_health_available_without_a_browser_bundle() {
    assert_eq!(
        RouteResponse::new("/v1/health")
            .observe()
            .expect("query API health"),
        json!({"status":200,"media":"application/json","code":null}),
        "removing the browser bundle must preserve the public health endpoint",
    );
}
