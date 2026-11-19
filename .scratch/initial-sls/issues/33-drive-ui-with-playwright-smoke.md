# 33: Drive the UI with a Playwright smoke suite

**What to build:** the browser e2e layer — a Playwright harness that spawns the real `sls`
server binary (private runtime, ephemeral or fixed port) and drives the served UI with headless
Chromium. The six smoke cases (A1, A4, C11, D16, D18, C13) run in the smoke stage under the
5-minute budget; the remaining browser cases land in a standard 15-minute deep stage.

**Blocked by:** [32: Relax the pipeline time gates](32-relax-pipeline-time-gates.md),
[26: Start the Move Away preset](26-start-move-away-preset.md),
[28: Cancel simulations](28-cancel-simulations-from-ui.md),
[29: Show the simulation dashboard](29-show-simulation-dashboard.md),
[30: Open the UI from the command line](30-open-ui-from-cli.md),
[31: Manage server lifecycle from the UI](31-manage-server-lifecycle-from-ui.md).

**Status:** completed

> Read first: the specification's Testing Decisions (the 24-case catalog and the smoke
> shortlist — this ticket implements the browser column), the three design pages under
> [`../18-web-ui-design/`](../18-web-ui-design/) (selectors must match the shipped DOM),
> `crates/sls-cli/tests/support/mod.rs` (how Rust fixtures spawn the real binary and read
> `server.json`), and `docs/local-pipeline.md` (smoke stage criteria: at least one enabled
> test, zero retries, the 5-minute budget from ticket 32).

## Goal & non-goals

**Goal.** A repeatable harness: each Playwright test creates a temp project directory and a
private runtime directory (`server.toml` with `port = 0`, or a free fixed port where a stable
origin is required — A4), spawns the real `sls` binary with `SLS_RUNTIME_DIR` set, reads the
published port from `server.json`, and browses `http://localhost:<port>`. The six smoke cases
and the remaining browser catalog cases (A2, A3, A5, B6–B10, C12, C14, D15, D17, D19, E20,
E21, F23, F24) each become one Playwright test.

**Non-goals.** No component-level cases (they stay in Vitest), no visual regression tooling, no
changes to the server or the UI except testability hooks that are proven harmless (none are
expected — the public API is the seam).

## Architecture

- Playwright lives in the frontend package: `@playwright/test` as a devDependency,
  `playwright.config.ts` with two projects — `ui-smoke` (the six cases, `timeout: 300_000` =
  the 5-minute smoke budget) and `ui-e2e` (the rest, `timeout: 900_000` = the 15-minute budget).
- A `tests/fixtures/server.ts` fixture: `startServer({ projectDir, port?: number })` → returns
  `{ baseUrl, serverId, stop() }`. It spawns the binary whose path comes from the `SLS_BIN`
  environment variable, waits for `server.json` to appear with a matching `/v1/health` probe
  (bounded polling, no fixed sleeps), and kills the process group in teardown.
- The `sls` binary must exist before the tests run: mise tasks
  `test:ui-smoke`/`test:ui-e2e` first run `cargo build -p sls-cli` then
  `SLS_BIN=target/debug/sls npx playwright test --project=ui-smoke|ui-e2e`.
- Smoke-stage wiring: add `test:ui-smoke` to `pipeline.sh` right after `test:smoke`;
  `test:ui-e2e` joins after `test:e2e`. Both write JUnit (`target/ui/smoke-junit.xml`,
  `target/ui/e2e-junit.xml` via the Playwright JUnit reporter) and `ci:artifacts.sh` gains the
  two files. Chromium comes from `npx playwright install --with-deps chromium` (Linux) /
  `npx playwright install chromium` (macOS) — a `ui:install-browsers` mise task; the hosted
  workflow runs it before `mise run ci`.

## Files

- `crates/sls-ui/web/package.json` — `@playwright/test` devDependency; `test:e2e:smoke` /
  `test:e2e:full` scripts.
- `crates/sls-ui/web/playwright.config.ts` — the two projects above, JUnit reporter.
- `crates/sls-ui/web/tests/fixtures/server.ts` — the server fixture.
- `crates/sls-ui/web/tests/smoke/` — one spec per smoke case: `a1-ui-serves.spec.ts`,
  `a4-recents-survive-restart.spec.ts`, `c11-first-run-lifecycle.spec.ts`,
  `d16-move-away-succeeds.spec.ts`, `d18-cancel-running.spec.ts`, `c13-tab-close-and-cli-visibility.spec.ts`.
- `crates/sls-ui/web/tests/e2e/` — one spec per remaining browser case (A2, A3, A5, B6–B10,
  C12, C14, D15, D17, D19, E20, E21, F23, F24).
- `mise.toml` — `ui:install-browsers`, `test:ui-smoke`, `test:ui-e2e` tasks.
- `.config/ci/pipeline.sh` — the two new stages.
- `.config/ci/artifacts.sh` — require the two JUnit files.
- `.github/workflows/ci.yml` — the browser-install step in both jobs.
- `docs/local-pipeline.md` — stage criteria for the two new stages; smoke criteria updated
  (the smoke stage now includes `test:ui-smoke`).
- `docs/smoke-tests.md` — document the six UI smoke cases and the harness invariants.

## Code to write

The fixture (core; everything else follows from it):

```ts
export type OwnedServer = { baseUrl: string; serverId: string; stop: () => Promise<void> };
export async function startServer(options: {
  projectDir: string;
  runtimeDir: string;
  port?: number; // "0" → ephemeral (default); a fixed port for origin-stability cases like A4
}): Promise<OwnedServer>;
```

Behavior contract: write `server.toml` (`port = <n>`) into `runtimeDir`, spawn
`SLS_BIN` with `["server", "serve"]`, `SLS_RUNTIME_DIR=runtimeDir`, stdio captured; poll for
`server.json` (bounded, e.g. 10 s) then `/v1/health`; resolve `baseUrl` from the published
port; `stop()` posts shutdown (if still answering) and kills the process group.

The smoke cases (exact expected observations):

- **A1** — open the base URL: the sidebar brand "SLS UI", the "Open project" empty state, and
  the footer server id render.
- **A4** — fixed-port start, open a project, stop the server process, start a new boot on the
  same runtime dir and port, reload: the last project auto-reopens.
- **C11** — open a temp project, start Move Away, observe `queued` then `running` with a
  progress bar, then `succeeded`.
- **D16** — after C11's success: the dashboard shows the derived `Move Away — <date>` name,
  `20 000 / 20 000`, and the frozen configuration (carrier 3.5 GHz line present).
- **D18** — start Move Away, click `■ Cancel` while running, observe the terminal
  `cancelled` state (badge and counts; cancelled jobs publish no error card by design).
- **C13** — while a job runs, close the page (new `browserContext`), reopen: job still
  running/succeeded; then submit a tiny job through the CLI against the same project and watch
  it appear in the UI within one polling interval.

## Acceptance criteria & definition of done

- [ ] All six smoke cases pass within the 5-minute stage budget on a clean machine (headless Chromium, no display server).
- [ ] The remaining browser catalog cases pass in the 15-minute deep stage; each is one test asserting the catalog's observation.
- [ ] `mise run ci` is green locally after the last edit, including the new stages and artifact checks; hosted Linux and macOS jobs stay green.
- [ ] Every fixture teardown kills its server process group and deletes its private directories; no test touches a real user runtime or project.
- [ ] EO/Angry Tests review applies to the harness's Rust-adjacent discipline: bounded polling (no fixed sleeps), one observation per test, real binaries only.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across five read-only rounds; ACCEPT after round 5 with zero open findings.
The merge is `4d28018`; the final gate passed 23/23 stages (1123 instrumented tests; smoke 6/6 in
~77 s; e2e 17/17 in ~142 s; zero leaked server processes). The browser tests proved three real
product bugs, fixed minimally with regression tests: the dashboard poll raced itself (in-flight
guard), the dashboard title used the dead deriveName (now per spec), and `sls export` timed out on
20 000-row exports (raw client bound 1 s → 30 s, documented as the export-specific tier and
covered by a slow-responder regression test). Spec amendment landed here: cancelled jobs show
badge and counts, no error card (error card is failed-only) — matching the server's accepted
cancellation semantics. Reviewer residual limits per round: pipeline inspected rather than rerun
(final rounds); hosted Linux/macOS CI not observed; the newContext-failure path verified by static
analysis; six stale `sls server serve` processes from an unrelated two-day-old worktree were noted
and left alone.
