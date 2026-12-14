# 05: Deliver reproducible onboarding and accurate documentation

**What to build:** Let a researcher evaluate Aestra from its repository, install it, complete a
first Job through the browser or CLI, and understand a real Result and the implemented model
boundaries. Deliver the complete README and aligned installation guidance with actual product
imagery, a reproducible Scenario/Result example, and the final implementation handoff.

**Blocked by:** 03 — Install and package both command names; 04 — Apply Aestra to the browser and
tray.

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). Requires the verified installation
behavior from [ticket 03](03-install-and-package-both-command-names.md) and the real branded
application from [ticket 04](04-apply-aestra-to-browser-and-tray.md). Canonical assets and the command
implementation are inherited transitively; they are not additional direct blockers.

- [x] The README presents the approved logo and purpose, useful build and license badges, and
      clear navigation. Its flow covers installation and first use, implemented models and
      functions, a real example, current limitations, future direction, and contribution guidance.
- [x] Installation and build/run guidance agree with the actual installer, source-install route,
      supported targets, dependencies, executable names, and compatibility behavior. Prepared
      artifacts are distinguished from releases actually published for download.
- [x] A first-use walkthrough is executed through the documented public commands and application:
      initialize or open a Project, inspect the Catalog, launch a bundled Scenario as a Job, inspect
      completion, and locate or plot the Result. Both browser and CLI are described as first-class
      frontends over the same shared loopback server.
- [x] The Result workflow explains the job-owned self-describing CSV and offline plotting through
      a Plot spec, with the optional plot renderer separated from ordinary simulation requirements.
      Documentation does not invent an HTTP Result download or browser plotting capability.
- [x] Include an actual screenshot of the implemented branded browser and a plot generated from a
      real Result of a documented bundled Scenario. Record enough configuration, units, and
      Provenance to reproduce and interpret the example; design mockups and fabricated Job values
      are not presented as product or scientific evidence.
- [x] Implemented coverage is accurately described: element and rectangular-array patterns,
      orientation, geometric steering, deterministic UMa LOS path loss, received power, thermal
      noise, SNR, slot-aligned trajectories, independent multi-UE links, PDSCH AWGN BLER lookup,
      seeded delivery, constant-bitrate traffic, and delivered goodput at their supported bounds.
- [x] Current limitations are explicit: downlink only, one gNodeB, independently evaluated UE
      links, fixed bundled Scenarios, bounded generated PDSCH curve coverage, and the absence of
      shared scheduling, interference/SINR, a full protocol stack, and richer fading or NLOS
      behavior. Do not imply arbitrary Scenario authoring or unsupported physical channels work.
- [x] Uplink, broader 3GPP network functions, and richer propagation are labeled future direction.
      Downlink is a current-version limitation, not the permanent project identity. No delivery date
      or claim of full 3GPP conformance or calibration is invented.
- [x] Relevant public documentation drops obsolete browser-only, retired-CLI, and single-UE claims.
      Historical specifications and superseded architecture decisions remain historical records
      rather than being rewritten to conceal the previous product state.
- [x] README imagery, badges, guide links, installation examples, and prepared GitHub metadata
      resolve and agree with the approved identity. Verify light/dark rendering and preserve the
      existing distribution-license information and font notices.
- [x] The work changes presentation and documentation only where needed for the approved feature;
      the numerical engine, scientific fixtures, Result fields, HTTP contracts, persisted work,
      and shared-server semantics remain preserved.
- [x] Run applicable formatting, spelling, link/resource, and actual command-walkthrough checks.
      Run the complete local `mise run ci` gate on the final combined candidate after the final
      retained source, test, fixture, build, or tooling edit; fix failures and report the exact
      result or execution blocker. This final verification supplements the earlier tickets' gates.
- [x] Review EO and Angry Tests compliance separately. Clearly identify any pending native Mac
      appearance check and its host limitation without presenting portable checks as native proof.
- [x] Present the final implementation diff, real screenshots, asset inventory and locations,
      command-compatibility notes, documented example, and verification results for review. Actual
      release publication, remote uploads/settings changes, and remote repository renaming remain
      outside this handoff.

## Comments

### Implementation notes (2026-12-14)

- **Delivered documentation:** reworked `README.md` around the approved Cell Mesh / Graphite
  `<picture>` lockup (light/dark), purpose statement, CI/release/license badges, section navigation,
  installation and first use, implemented models and bounds, a real worked example, the offline
  Result/Plot-spec workflow, explicit current limitations, future direction, and development and
  contribution guidance. Aligned `docs/build-and-run.md` (full Scenario CLI table, co-equal browser
  and CLI frontends, "New Job" terminology, pre-existing-directory requirement for `project init`,
  offline plotting dependencies), `docs/api/server-api.md` (User surface), `docs/development.md`
  (`aestra plot`, native build prerequisites), `docs/api/future-server-api.md` and
  `docs/smoke-tests.md` (co-equal frontend wording), and the public reproduction guides under
  `docs/science/reference/` and `docs/examples/boresight-crossing/` (`aestra` primary, `sls` alias).
  Prepared `aestra-<target>.tar.gz` packaging is explicitly distinguished from the currently
  published legacy `v0.1.0` (`sls-<target>.tar.gz`) release. Historical specs and superseded ADRs
  remain untouched; MIT/Apache-2.0 and the Cantarell SIL OFL 1.1 notices are preserved.
- **Executed walkthrough:** ran `target/debug/aestra` and `target/debug/sls` against an isolated
  runtime (`SLS_RUNTIME_DIR=/tmp/opencode/aestra-ticket05/runtime`, `port = 0`) and Project
  (`/tmp/opencode/aestra-ticket05/project`): `project init` (on a pre-created directory),
  `scenario ls`, attached `run move-away`, detached `sls run throughput-falloff` + `sls wait`,
  `ps`, `inspect`, `server status`, and `server shutdown`. Verified the `sls` compatibility alias
  and script exit/output behavior (progress on stderr; summaries/JSON on stdout).
- **Real example and Provenance:** added the real branded browser captures and three offline
  `aestra plot` PNGs plus their Vega-Lite Plot specs to the working tree under `docs/examples/first-job/` with a full
  reproduction guide. Primary plot: `move-away` Job `b66c959c-2099-429b-8635-41bf73e2c8a9`
  (20 000 ticks, SNR 54.371 → 48.309 dB from 100 m to 200 m), matching the independent 70-digit
  `mpmath` reference within 1e-8 dB. Secondary run: `throughput-falloff` Job
  `ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc` (MCS 28, TBS 3072 bit, 6.144 Mbps CBR, seed 42; SNR
  28.589 → 12.680 dB; seeded goodput transition across 1 643.757–1 834.717 m). Offline re-rendering
  with the server stopped reproduced the PNG bytes identically. No engine, fixture, Result field,
  HTTP route, or persistence change was made.
- **Verification:** `mise run fmt` and the complete local `mise run ci` gate passed all 23 stages on
  the final tree (1 145 Rust tests: 5 smoke, 339 unit, 682 integration, 119 E2E; 339/339 in
  coverage at 66.24% lines / 70.23% functions / 70.09% regions; 86/86 Vitest, 6/6 UI smoke, 18/18
  UI E2E). An earlier attempt hit the known 30 s HTTP read-timeout flake in
  `sls-server::e2e persistence::rejects_a_historical_job_through_another_projects_route` under
  concurrent 20 000-tick load; the unchanged tree passed on the complete rerun.
- **Independent review:** resolved all 11 review findings (H1–m11: `mkdir -p` before `project init`,
  legacy-installer `sls` note, installer checksum/PATH wording, `u < BLER` error-branch phrasing,
  "New Job"/"Job list" labels, co-equal frontend wording in API/smoke docs, `aestra` spelling in
  reproduction guides, exact `x = 1000 + 1500·i/19999` trajectory, native build-package cleanup,
  and screenshot/plot provenance reconciliation).
- **Native Mac acceptance — PENDING:** desktop macOS tray interaction, light/dark/Retina appearance,
  and accessibility remain pending under `.scratch/tray-icon/verification/macos-menu.md`; portable
  Linux/headless checks are not native proof. All changes remain uncommitted in the working tree.
