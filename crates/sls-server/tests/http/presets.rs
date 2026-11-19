//! Deep numerical spot-check of the committed Perpendicular Crossing preset:
//! the 30 000-tick scenario behind the second New Simulation card, submitted
//! through the public HTTP API exactly as the browser preset pipeline submits
//! it (static admission, then the tick stream with its declared tick count),
//! with the promised SNR parabola asserted from the public `/result` table.
//!
//! Deep suite: this fixture runs the full 30 000-tick scenario through the real
//! service code and reads a ~20 MB result table, so it is classified deep (a
//! full process/resource check), not a fast isolated check.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient, HttpService, Service, Streaming};

use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::space::{RuntimeSpace, TemporaryStorage};

const CROSSING_TICK: usize = 15_000;
const LAST_TICK: usize = 29_999;

/// Recorded start/end agreement tolerance, in dB. The trajectory is symmetric
/// (UE `[100,-150,1.5]` to `[100,+150,1.5]` at fixed `x = 100`), so both ends
/// see the same distance and mirrored geometric steering and their `snr_db`
/// agrees exactly (observed 0.0 dB between the committed asset run's ends). The
/// bound is the `1e-8` dB tolerance of the independent-reference vocabulary
/// used by the committed evaluation reference (docs/science/reference/scenario);
/// it guards f64 rounding in the mirrored azimuth evaluations without diluting
/// the exactness the symmetry promises.
const SYMMETRIC_ENDS_TOLERANCE_DB: f64 = 1e-8;

/// The committed preset assets behind the Perpendicular Crossing card.
struct CommittedCrossing {
    directory: PathBuf,
}

impl CommittedCrossing {
    fn assets() -> Self {
        Self {
            directory: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../sls-ui/presets/perpendicular-crossing"),
        }
    }

    fn configuration(&self) -> Result<Value, Failure> {
        Ok(serde_json::from_slice(&std::fs::read(
            self.directory.join("configuration.json"),
        )?)?)
    }

    fn ticks(&self) -> Result<String, Failure> {
        Ok(std::fs::read_to_string(self.directory.join("ticks.jsonl"))?)
    }
}

/// One owned service with one private project, ready for a preset submission.
struct PresetService {
    client: HttpClient,
    port: u16,
    jobs: String,
    _server: OwnedServer,
    _project: tempfile::TempDir,
}

impl PresetService {
    fn launch() -> Result<Self, Failure> {
        let runtime = RuntimeSpace::new("sls presets runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        let client = HttpClient::new(port);
        let project = RuntimeSpace::new("sls presets project ").directory()?;
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let id = opened["id"].as_str().ok_or("project ID missing")?;
        Ok(Self {
            client,
            port,
            jobs: format!("/v1/projects/{id}/jobs"),
            _server: server,
            _project: project,
        })
    }

    fn admit(&self, configuration: &Value) -> Result<String, Failure> {
        let (status, admitted) = self.client.exchange(
            "POST",
            &self.jobs,
            Some(&json!({"configuration":configuration})),
        )?;
        if status != 202 {
            return Err(format!("preset admission failed ({status}): {admitted}").into());
        }
        Ok(admitted["id"]
            .as_str()
            .ok_or("admitted ID missing")?
            .to_owned())
    }

    fn stream_ticks(&self, id: &str, ticks: &str) -> Result<(), Failure> {
        let mut lines = ticks.lines().map(str::to_owned);
        let declared = u64::try_from(ticks.lines().count())?;
        let (status, problem) =
            self.client
                .stream(&format!("{}/{id}/ticks", self.jobs), declared, &mut lines)?;
        if status != 202 {
            return Err(format!("tick stream failed ({status}): {problem}").into());
        }
        Ok(())
    }

    fn get(&self, path: &str) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!("http://127.0.0.1:{}{path}", self.port))
            .call()?;
        Ok(response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_json()?)
    }

    fn terminal(&self, id: &str) -> Result<Value, Failure> {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let job = self.get(&format!("{}/{id}", self.jobs))?;
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            if Instant::now() >= deadline {
                return Err(format!("preset job {id} did not finish: {job}").into());
            }
        }
    }

    fn snr_samples(&self, id: &str) -> Result<[f64; 3], Failure> {
        let result = self.get(&format!("{}/{id}/result", self.jobs))?;
        let rows = result["observation"]["rows"]
            .as_array()
            .ok_or("result rows missing")?;
        let snr_db = |index: usize| {
            rows.get(index)
                .and_then(|row| row["snr_db"].as_f64())
                .ok_or("snr_db missing from the result row")
        };
        Ok([snr_db(0)?, snr_db(CROSSING_TICK)?, snr_db(LAST_TICK)?])
    }
}

/// The three SNR samples of one full preset run: both trajectory ends and the
/// boresight crossing (tick 15 000, the closest approach at `y = 0`).
struct CrossingSnr {
    start_db: f64,
    crossing_db: f64,
    end_db: f64,
}

impl CrossingSnr {
    fn observed() -> Result<Self, Failure> {
        let assets = CommittedCrossing::assets();
        let service = PresetService::launch()?;
        let id = service.admit(&assets.configuration()?)?;
        service.stream_ticks(&id, &assets.ticks()?)?;
        let terminal = service.terminal(&id)?;
        if terminal["state"] != "succeeded" {
            return Err(format!("preset job failed: {terminal}").into());
        }
        let [start_db, crossing_db, end_db] = service.snr_samples(&id)?;
        Ok(Self {
            start_db,
            crossing_db,
            end_db,
        })
    }
}

#[test]
fn peaks_snr_at_the_crossing_and_matches_at_the_symmetric_ends() {
    let snr = CrossingSnr::observed()
        .expect("run the committed perpendicular-crossing preset through the public API");
    assert!(
        snr.crossing_db > snr.start_db
            && snr.crossing_db > snr.end_db
            && (snr.start_db - snr.end_db).abs() <= SYMMETRIC_ENDS_TOLERANCE_DB,
        "expected the crossing tick {CROSSING_TICK} SNR to peak above both symmetric \
         ends and the ends to agree within {SYMMETRIC_ENDS_TOLERANCE_DB} dB, observed \
         start {:.12} dB, crossing {:.12} dB, end {:.12} dB",
        snr.start_db,
        snr.crossing_db,
        snr.end_db
    );
}
