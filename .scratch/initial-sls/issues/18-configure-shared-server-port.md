# 18: Configure the shared server's port

**What to build:** the shared loopback server binds a static, configurable port (default `8935`)
instead of always binding an ephemeral port, so the SLS UI address is stable and bookmarkable.
A bind conflict fails startup with a readable error; `port = 0` keeps the current ephemeral
behavior for tests.

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: [the web UI specification](../18-web-ui.md), `crates/sls-server/src/service.rs`
> (the whole `serve` flow), `crates/sls-server/src/discovery.rs`
> (`RuntimeDirectory`, `UserRuntime`, 0700 validation), `docs/standards/elegant-objects.md`,
> `docs/standards/angry-tests.md`, and `docs/local-pipeline.md` (prose/tooling policy).

## Goal & non-goals

**Goal.** Port selection order: `SLS_PORT` environment variable → `server.toml` in the runtime
directory → default `8935`. `port = 0` means ephemeral (unchanged behavior). When the configured
port is taken, the server fails to start with an error that names the port and tells the user
where to change it. Discovery continues to publish the actual bound port.

**Non-goals.** No other configuration keys, no port changes for the TUI, no Windows support work,
no changes to the `/v1` API surface.

## Architecture

One small module owns the resolution; `serve` uses it before binding. The config file is a wire
record at the serialization boundary — it makes no decisions itself. All existing tests must
keep passing, which requires pinning every private test runtime directory to an ephemeral port
via a `server.toml` containing `port = 0` (otherwise every parallel test would try to bind
`8935`).

## Files

- `crates/sls-server/src/port.rs` — new: the resolution policy.
- `crates/sls-server/src/service.rs` — bind the resolved port in `serve` (today:
  `TcpListener::bind("127.0.0.1:0")` at the line that builds the `ServiceRecord`).
- `crates/sls-server/src/lib.rs` — nothing to export; `port` is internal to the server.
- `crates/sls-server/Cargo.toml` — add `toml = "1.2"` to dependencies (already used by
  `sls-cli`; the workspace `deny` allowlist already accepts it).
- Fixture sites that create a private runtime directory for a **real** server (write
  `port = 0` there): `crates/sls-server/tests/support/space.rs` (`RuntimeSpace::directory`),
  `crates/sls-cli/tests/support/mod.rs` (the `Workflow`/`Process` runtime creation),
  `crates/sls-cli/tests/support/persistence.rs` (restart fixtures that spawn the real binary).
  The fake-peer monitor tests that write a fake `server.json` never start a real server and are
  unaffected.
- `docs/api/server-api.md` — document port selection under "Local discovery and process
  ownership".

## Code to write

`crates/sls-server/src/port.rs` (complete; every object binds only, behavior lives on a trait):

```rust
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
            let text = value.to_str().ok_or("SLS_PORT must be valid UTF-8")?;
            return text.parse::<u16>().map_err(|_| {
                format!("SLS_PORT must be an integer in 0..65536, got {text:?}").into()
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
```

In `service.rs`, replace the bind line with (the `format!` → `Failure` conversion is the
established error idiom of this codebase):

```rust
let port = PortPolicy::new(std::env::var_os("SLS_PORT").as_deref(), &self.directory.join("server.toml"))
    .port()?;
let socket = std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|error| -> Failure {
    format!(
        "cannot bind 127.0.0.1:{port}: {error}; change the port in {} or SLS_PORT",
        self.directory.join("server.toml").display()
    )
    .into()
})?;
```

Everything after (`nodelay`, listener, `ServiceRecord` from `server_addr`, publication, readiness)
stays exactly as it is; `port = 0` still yields the kernel-chosen port through the same
`server_addr()` call.

In each fixture site listed above, after creating the private runtime directory write:

```rust
std::fs::write(runtime.path().join("server.toml"), "port = 0\n")?;
```

## Test suite

- Unit (`crates/sls-server/src/port.rs`, `#[cfg(test)]`): resolution precedence and failures —
  `prefers_the_environment_over_the_file`, `falls_back_to_the_default_without_a_file`,
  `reads_the_port_from_the_configuration_file`, `rejects_a_non_numeric_environment_value`,
  `rejects_unknown_configuration_keys`. Each test: one final assertion, verb-led name, under
  40 lines, per the Angry Tests rules.
- Integration (process seam, `crates/sls-cli/tests/e2e/`): `reports_a_clear_failure_when_the_configured_port_is_taken` —
  hold a `TcpListener::bind("127.0.0.1:0")` for the whole test, write its port into the private
  runtime's `server.toml`, launch the real binary with `["server", "serve"]`, and assert a
  nonzero exit whose stderr names the port and the config file. Holding the listener makes the
  conflict deterministic — no sleeps, no port reuse race.
- Existing suites: unchanged except for the fixture pinning above; they now prove the
  configured `port = 0` path end-to-end (bind → publish → health).

## Acceptance criteria & definition of done

- [ ] `SLS_PORT` overrides the file; the file overrides the default; `0` keeps ephemeral binding.
- [ ] A held configured port fails startup with the readable message; no silent fallback.
- [ ] `mise run fmt` and `mise run lint:spelling` pass, and the full `mise run ci` is green locally after the last edit.
- [ ] EO/Angry Tests review: constructors bind only; the new test bodies are single-assertion and verb-led.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; the review converged to ACCEPT with zero
remaining findings. The merge is `624221e`; the final gate passed 21/21 stages with 1088/1088
instrumented tests (smoke 19). Review rounds: REJECT (five findings: pinned third-party error
wording, non-independent default assertion, constructor clock work, inline fixture acquisition,
`SLS_PORT` fixture leakage) → REJECT (one remaining: message fragments still pinned) → ACCEPT.
Implementation note: fixture isolation for the in-process server required an optional port
override collaborator (`HttpService::with_port`); the CLI composition root preserves the
documented `SLS_PORT` > `server.toml` > `8935` precedence.
