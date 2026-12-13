//! Web-root contracts: the embedded Aestra UI build served beside the `/v1` API.
use crate::support::resources::{Boot, OwnedServer, Readiness};
use crate::support::space::{RuntimeSpace, TemporaryStorage};
use serde_json::{Value, json};
use sls_server::{HttpService, Service};
use std::sync::mpsc;
use std::time::Duration;

/// One raw response to a single web-root request against an owned server.
struct WebAsset<'a> {
    path: &'a str,
}

impl<'a> WebAsset<'a> {
    fn new(path: &'a str) -> Self {
        Self { path }
    }
}

impl WebAsset<'_> {
    fn observe(&self) -> Result<Value, sls_server::Failure> {
        let runtime = RuntimeSpace::new("sls web root runtime ").directory()?;
        let service_path = runtime.path().to_owned();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            HttpService::new(&service_path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(sender))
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
            .and_then(|header| header.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let cache = response
            .headers()
            .get("Cache-Control")
            .and_then(|header| header.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let declared = response
            .headers()
            .get("Content-Length")
            .and_then(|header| header.to_str().ok())
            .and_then(|text| text.parse::<usize>().ok())
            .unwrap_or_default();
        let bytes = response.body_mut().read_to_vec()?;
        let document: Option<Value> = serde_json::from_slice(&bytes).ok();
        let detail = document.and_then(|body| body["detail"].as_str().map(str::to_owned));
        Ok(json!({
            "status": status,
            "media": media,
            "cache": cache,
            "declared": declared,
            "bytes": bytes.len(),
            "detail": detail,
            "shell": String::from_utf8_lossy(&bytes).contains("<title>Aestra</title>"),
        }))
    }
}

#[test]
fn serves_the_ui_index_at_the_web_root() {
    assert_eq!(
        WebAsset::new("/").observe().expect("read the web root"),
        json!({"status":200,"media":"text/html; charset=utf-8","cache":"no-store","declared":542,"bytes":542,"detail":null,"shell":true}),
        "GET / must serve the embedded Aestra UI shell"
    );
}

#[test]
fn serves_a_hashed_asset_with_its_content_type() {
    assert_eq!(
        WebAsset::new("/assets/index-DNqerpXm.js")
            .observe()
            .expect("read the hashed script"),
        json!({"status":200,"media":"application/javascript","cache":"no-store","declared":248806,"bytes":248806,"detail":null,"shell":false}),
        "a committed hashed build file must be served with its media type and exact length"
    );
}

#[test]
fn serves_the_embedded_brand_resources_with_image_content_types() {
    assert_eq!(
        [
            "/aestra-logo-dark.svg",
            "/aestra-favicon.svg",
            "/aestra-favicon.ico"
        ]
        .map(|path| {
            let observed = WebAsset::new(path).observe().expect("read a brand asset");
            (observed["status"].clone(), observed["media"].clone())
        }),
        [
            (json!(200), json!("image/svg+xml")),
            (json!(200), json!("image/svg+xml")),
            (json!(200), json!("image/x-icon")),
        ],
        "the embedded logo and favicons must be served as images without checkout files"
    );
}

#[test]
fn rejects_an_unknown_asset_as_route_not_found() {
    assert_eq!(
        WebAsset::new("/assets/index-absent.js")
            .observe()
            .expect("probe an unknown asset"),
        json!({"status":404,"media":"application/problem+json","cache":"no-store","declared":163,"bytes":163,"detail":"Unknown asset","shell":false}),
        "an unknown asset must keep the standard structured route problem"
    );
}

#[test]
fn rejects_the_former_preset_assets_as_unknown_routes() {
    let expected = json!({"status":404,"media":"application/problem+json","cache":"no-store","declared":163,"bytes":163,"detail":"Unknown asset","shell":false});
    assert_eq!(
        [
            "/move-away/configuration.json",
            "/move-away/ticks.jsonl",
            "/perpendicular-crossing/configuration.json",
            "/perpendicular-crossing/ticks.jsonl",
        ]
        .map(|path| (
            path,
            WebAsset::new(path)
                .observe()
                .expect("probe a former preset asset"),
        )),
        [
            ("/move-away/configuration.json", expected.clone()),
            ("/move-away/ticks.jsonl", expected.clone()),
            (
                "/perpendicular-crossing/configuration.json",
                expected.clone()
            ),
            ("/perpendicular-crossing/ticks.jsonl", expected),
        ],
        "every former preset asset URL must now answer the standard structured route problem"
    );
}

#[test]
fn keeps_the_v1_api_working_when_the_web_root_exists() {
    assert_eq!(
        WebAsset::new("/v1/health")
            .observe()
            .expect("query health beside the web root"),
        json!({"status":200,"media":"application/json","cache":"no-store","declared":69,"bytes":69,"detail":null,"shell":false}),
        "the `/v1` API must be byte-identical now that the web root exists"
    );
}

#[test]
fn answers_a_traversal_path_with_route_not_found() {
    assert_eq!(
        WebAsset::new("/../Cargo.toml")
            .observe()
            .expect("probe a traversal path"),
        json!({"status":404,"media":"application/problem+json","cache":"no-store","declared":163,"bytes":163,"detail":"Unknown asset","shell":false}),
        "a traversal path must never match an embedded asset"
    );
}

#[test]
fn keeps_unknown_v1_gets_on_the_api_route() {
    assert_eq!(
        WebAsset::new("/v1/nothing")
            .observe()
            .expect("probe an unknown API route"),
        json!({"status":404,"media":"application/problem+json","cache":"no-store","declared":167,"bytes":167,"detail":"Unknown API route","shell":false}),
        "an unknown `/v1` GET must keep the API route reply, never the UI asset lookup"
    );
}

#[test]
fn sends_no_store_for_the_web_root() {
    assert_eq!(
        WebAsset::new("/").observe().expect("read the web root")["cache"],
        json!("no-store"),
        "the web root must carry the shared no-store cache policy"
    );
}
