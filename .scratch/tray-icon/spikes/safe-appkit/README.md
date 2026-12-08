# Safe AppKit spike (ticket 06)

Disposable experiment for
[`.scratch/tray-icon/issues/06-native-feasibility.md`](../../issues/06-native-feasibility.md).
It answers: can safe Rust (`unsafe_code = "forbid"`, no first-party `unsafe`)
express the complete requested SLS tray interaction with the
objc2/objc2-app-kit stack?

**Answer: yes at the API/type level.** The worker-to-main-thread handoff —
the step an earlier revision of this spike wrongly declared impossible — is
`dispatch2::MainThreadBound<T>`: `Send + Sync` for any `T`, constructed with
a `MainThreadMarker`, accessed only through `get(mtm)` on the main thread.
Full analysis in
[`../../research/02-native-feasibility.md`](../../research/02-native-feasibility.md).
This crate is deliberately outside the SLS workspace (empty `[workspace]`
table) and is not production code. It contains one unit test (the readiness
relay) and one `compile_fail` doctest (the unsafe-shaped capture); a
disposable spike carries no further test suite.

## What the spike does

- Creates an accessory `NSApplication`, an `NSStatusItem`, and an `NSMenu`
  whose header item is a composed `NSView`: a placeholder logo `NSImageView`
  (SF Symbol `square.grid.2x2` as temporary artwork), the label
  `sls server`, a status indicator `NSImageView` (`circle.fill`, tinted gray
  or green), and the status text; a separator and a separate version row
  follow. All safe public APIs; click-to-open is supplied by AppKit from
  `setMenu`, with no callback.
- Spawns one worker (`Watchdog`) that performs bounded loopback HTTP probes
  of a real SLS server (`GET /v1/health`, `GET /v1/server`, 1 s timeouts,
  1 s pause) and hands each immutable observation to the main queue through
  `DispatchQueue::main().exec_async`. The closure reaches the
  `Arc<MainThreadBound<Presentation>>` via `MainThreadMarker::new()` and
  mutates the labels, indicator tint, and version **live, including while
  the menu is open** (the main queue is drained in the common run-loop
  modes, which include menu tracking).
- On a verified server stop (two consecutive connection refusals) the
  presentation removes the status item (`NSStatusBar::removeStatusItem`) and
  stops the application (`NSApplication::stop`, which — unlike `terminate:` —
  returns and lets `run()` return), the worker returns, `main` joins it, and the
  presentation is unwrapped with `MainThreadBound::into_inner(mtm)` so it
  drops on the main thread without a run-loop hop. No `process::exit` in
  the worker, no menu quit command, no signal to any other process.
- Demonstrates the proposed readiness handoff in isolation:
  `ReadinessRelay` is a mechanical `Write` adapter that forwards every byte
  and flush unchanged, frames the one complete flushed readiness record,
  and notifies a listener only after the record is complete — launch work
  never runs inside `write`/`flush`, so the server's startup receive loop
  is never blocked. One unit test pins this behavior.

## Verified on the Linux dev host (2026-12-08)

- `cargo +1.94.0 check --target aarch64-apple-darwin --all-targets` passes
  with `unsafe_code = "forbid"` active (type-check only; no link, no AppKit
  runtime).
- `cargo +1.94.0 clippy --target aarch64-apple-darwin --all-targets -- -D warnings`
  passes; host `cargo +1.94.0 clippy --all-targets -- -D warnings` passes.
- `cargo +1.94.0 test` **runs on this Linux host**: the AppKit modules and
  dependencies are target-gated to macOS, so the std-only modules (readiness
  relay, loopback probing) build and test anywhere. The readiness unit test
  passes: it flushes after an incomplete record and asserts nothing is
  announced, then asserts the forwarded bytes, the forwarded flush count,
  and exactly one announced complete record.
- `cargo +1.94.0 fmt --check` passes.
- Negative control (retained as a `compile_fail` doctest in
  `src/delivery.rs`, which is macOS-gated and therefore executes only under
  `cargo test` on a Mac): capturing a raw `Retained<NSStatusItem>` in the
  `Send` closure does not compile (E0277). This shows why the original
  hand-rolled handoff failed; it does **not** show that no safe wrapper
  exists — `MainThreadBound` is exactly that wrapper.

## Not verified here (requires a Mac)

Linking, the `compile_fail` doctest run, and all GUI behavior.

### Reproduction on macOS

Minimum OS for the spike: **macOS 11** (the SF Symbol factory
`imageWithSystemSymbolName:accessibilityDescription:` is 11.0+; everything
else used is older). The product's minimum macOS remains a spec decision.

1. Install a recent stable Rust toolchain (the repo pins 1.94.0) and Xcode
   command line tools.
2. Build, lint, and test the spike:

   ```sh
   cd .scratch/tray-icon/spikes/safe-appkit
   cargo check && cargo clippy --all-targets -- -D warnings && cargo test
   ```

3. Start an isolated SLS server in its own runtime directory (separate from
   any everyday SLS service) and read its port and boot UUID from the
   runtime registration:

   ```sh
   export SLS_RUNTIME_DIR="$(mktemp -d)"
   sls server serve &            # or the checkout's target/debug/sls
   sls server status             # prints "running   server_id: <uuid>   port: <port>   version: <x.y.z>"
   ```

   (The `--json` variant prints the `/v1/server` body, which has no port;
   alternatively read `"$SLS_RUNTIME_DIR/server.json"` with jq/Python.)

4. Run the spike against that port:

   ```sh
   cargo run -- <port>
   ```

5. Expected observations: an `SLS` status item appears; clicking it opens
   the custom menu (logo, `sls server`, gray→green indicator with
   `Running`, separator, `Version <x.y.z>` row); stopping the server
   (`sls server shutdown`, or terminating the `serve` process) makes the menu
   show `Unknown` on the first failed probe, then the item is removed and
   the spike exits within ~2 s of the verified stop.
6. Record the observed behavior (screenshots, timings) in the research
   report before treating any native acceptance criterion as met.
