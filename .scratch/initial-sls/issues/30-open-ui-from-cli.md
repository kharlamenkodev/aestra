# 30: Open the UI from the command line

**What to build:** a new `sls ui` command: discover-or-start the shared server (exactly like the
monitor does), print the address, and open the default browser at
`http://localhost:<port>`. Because ticket 18 made the port static and configurable, the printed
address is stable and bookmarkable.

**Blocked by:** [18: Configure the shared server's port](18-configure-shared-server-port.md).

**Status:** completed

> Read first: `crates/sls-cli/src/lib.rs` (the `Commands`/`ServerAction`/`Action`/`Invocation`
> mapping — add `Ui` alongside `Serve`/`Shutdown`), `crates/sls-cli/src/monitor.rs`
> (`Application::execute` dispatch — the `connect()` call returns the `ServiceRecord` with the
> port), `crates/sls-cli/src/main.rs` (error reporting: `sls: {error}`, exit 1), and the
> specification story 2.

## Goal & non-goals

**Goal.** `sls ui` behaves as: if no server runs, it starts one (same spawn/readiness path as
every other client command); it prints `SLS UI: http://localhost:<port>` on stdout; it launches
the platform's browser opener with that URL and does not wait for the opener to exit. If the
opener cannot be launched, it prints the address anyway and reports the opener failure as a
readable error without killing the started server.

**Non-goals.** No change to `sls` (the TUI stays the default command), no Windows-specific work
beyond the documented opener dispatch, no UI-side changes.

## Architecture

- A boundary object owns browser launching: `trait BrowserOpening { fn open(&self, url: &str) ->
  Result<(), Failure> }` with `SystemBrowser` picking the opener by `std::env::consts::OS`
  (`xdg-open` on Linux, `open` on macOS, `cmd /C start ""` elsewhere) and spawning it with
  `Command::new(...).spawn()` — deliberately not waited on. The URL always comes from the
  discovery `ServiceRecord.port`, never from the config file directly (discovery is the single
  source of truth).
- `Action::Ui` dispatch: `let record = location.connect()?;` then print, then open. The server
  is already alive and holding its locks by the time the browser opens.
- Tests stay honest without faking: the e2e test prepends a stub `xdg-open` shell script to
  `PATH` that appends its argument to a file, runs the real `sls ui` against a private runtime,
  and asserts the file contains exactly `http://localhost:<port from server.json>` plus the
  stdout line. The macOS job runs the same test through the `open` branch (stub named `open`).

## Files

- `crates/sls-cli/src/lib.rs` — `Commands::Ui`, `Action::Ui`, the mapping arm, and a unit test
  mirroring `selects_the_foreground_service_for_automatic_startup`.
- `crates/sls-cli/src/monitor.rs` — the dispatch arm.
- `crates/sls-cli/src/browser.rs` — new: `BrowserOpening`, `SystemBrowser`.
- `crates/sls-cli/tests/e2e/` — the stub-opener test.

## Code to write

`crates/sls-cli/src/browser.rs`:

```rust
//! Opens the default browser at the SLS UI address.

use std::process::Command;

use crate::Failure;

/// Opens a URL in the user's default browser.
pub trait BrowserOpening {
    fn open(&self, url: &str) -> Result<(), Failure>;
}

/// The platform browser opener; never waits for the browser process.
pub struct SystemBrowser;

impl BrowserOpening for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), Failure> {
        let (program, arguments): (&str, Vec<&str>) = match std::env::consts::OS {
            "macos" => ("open", vec![url]),
            "windows" => ("cmd", vec!["/C", "start", "", url]),
            _ => ("xdg-open", vec![url]),
        };
        Command::new(program).args(arguments).spawn().map_err(|error| {
            format!("cannot open the browser via {program}: {error}").into()
        })?;
        Ok(())
    }
}
```

In `monitor.rs`, the new dispatch arm (patterned on `Action::Monitor`):

```rust
Action::Ui => {
    let record = location.connect()?;
    let url = format!("http://localhost:{}", record.port);
    println!("SLS UI: {url}");
    SystemBrowser.open(&url)
}
```

## Test suite

- Unit (`lib.rs`): `maps_the_ui_subcommand_to_the_ui_action`.
- E2E (real binary, stub opener on `PATH`, private runtime with `port = 0`):
  `opens_the_default_browser_at_the_discovered_address` — one final assertion comparing the
  stub-recorded URL with the published `server.json` port; also asserts the stdout line.
  Classified deep; reuses the existing `Process` fixture.

## Acceptance criteria & definition of done

- [ ] `sls ui` starts the server when needed, reuses a live one, prints the address, and opens the browser at it.
- [ ] An opener failure reports the error without stopping the already-started server.
- [ ] `sls` with no arguments still opens the TUI monitor (existing suites green).
- [ ] `mise run fmt` and the full `mise run ci` pass locally after the last edit; the e2e test passes on both Linux and macOS CI.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2 with zero open findings.
The merge is `323b728`; the final gate passed 21/21 stages with 1122/1122 instrumented tests
(`browser.rs` at 92% lines). Round 1 found two findings — the browser e2e fixture polled with a
sleep and could read an empty/partial recorded file, and the Process fixture was mutated after
construction — both fixed (event-based output-channel wait; `Process::with_path` secondary
constructor). Recorded non-blocking note: the opener inherits the CLI's standard streams
(deliberate; a caller capturing `sls ui` output may stay blocked until the browser closes its
inherited stdout). Reviewer residual limits: no pipeline rerun; no macOS/Windows execution;
opener-failure server-survival verified by structure, not end-to-end.
