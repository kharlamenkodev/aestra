# 03: Install and package both command names

**What to build:** Give a user a consistent installation and update experience that installs the
primary `aestra` command and preserves `sls` compatibility. Prepare complete release archives,
checksums, and license notices, and verify that the documented installation routes provide working
executables outside the source checkout.

**Blocked by:** 02 — Introduce aestra with legacy compatibility.

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). Requires the dual-name behavior
from [ticket 02](02-introduce-aestra-command-with-legacy-compatibility.md). This ticket prepares
distribution; publishing a release remains outside its scope.

- [x] Source installation provides both executable names and identifies `aestra` as primary. The
      documented source-install route is exercised in an isolated installation location.
- [x] Prepared release archives for the supported Linux x86_64 and Apple Silicon macOS targets
      contain the promised executable names and required third-party notices. The corresponding
      build, artifact collection, and checksum preparation agree on archive names and contents.
- [x] The installer selects available release artifacts, validates their checksums, and installs
      both command names with appropriate permissions and notices. A failed integrity check does
      not install an unverified executable or falsely report success.
- [x] Existing user-selected install prefixes and environment-variable overrides continue to work.
      Reinstallation and updates preserve the intended command availability and do not relocate
      existing Projects, Results, or runtime configuration.
- [x] The transition from currently published legacy archives to prepared Aestra archives is
      explicit and tested. Installer behavior and messages describe the actual installed build;
      they do not assume that an unpublished branded archive exists or promise unshipped features.
- [x] Installation and failure guidance names the actual command available to the user. Supported
      operating-system and architecture limits remain accurate; no new platform support is claimed.
- [x] Process/filesystem checks use owned local archives and release metadata to exercise install,
      update, selected-prefix, missing-artifact, and checksum-failure behavior without Internet
      access or modifications to the user's real shell configuration and installation.
- [x] The installed-build checks demonstrate that both names work outside the checkout and retain
      the shared runtime and stored-work compatibility established by ticket 02. Reuse the public
      process seam; add narrowly scoped installer fixtures only where existing support is absent.
- [x] Necessary installation guidance is updated together with the packaging change so this slice
      is independently usable and verifiable. The complete onboarding and model documentation
      remains the responsibility of the final documentation ticket.
- [x] No release is published, remote assets uploaded, or remote repository settings changed.
      Record what is prepared locally and what still requires a later publication step.
- [x] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance, including installer fixtures and framework boundaries, separately.

## Comments

### Implementation notes (2026-12-13)

- **Archive and checksum naming:** `.config/ci/package-release.sh <target> <binary-dir> <licenses> <out-dir>`
  is the single packaging entry point used by `.github/workflows/release.yml` for both supported
  targets (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`). It stages `aestra` and `sls`
  (mode `0755`) plus `THIRD_PARTY_LICENSES.md` (mode `0644`) into `aestra-<target>.tar.gz`, writes
  `aestra-<target>.tar.gz.sha256`, and the publish job aggregates `aestra-*.tar.gz.sha256` into
  `sha256sums.txt`. `about.hbs` now names both binaries.
- **Explicit legacy transition:** `install.sh` downloads the release metadata, selects
  `aestra-<target>.tar.gz` when that asset is listed (installing both `aestra` and `sls`), and
  otherwise falls back to the legacy `sls-<target>.tar.gz` layout published for `v0.1.0` (installing
  `sls` and the notices only, and stating plainly that the installed build does not include
  `aestra`). Neither archives nor the documentation claim that a branded release is already
  published.
- **Integrity, prefix, and state preservation:** The installer matches the exact archive filename in
  `sha256sums.txt` and verifies it with `sha256sum`/`shasum` before extracting into a private staging
  directory, validating required members, or touching `SLS_INSTALL_DIR` (default `~/.local/bin`).
  Checksum failures, missing target assets, or incomplete archives exit nonzero without overwriting
  existing commands or printing an install success line. Re-running updates both commands and adds
  the `PATH` export to `.bashrc`/`.zshrc` at most once; runtime configuration (`SLS_RUNTIME_DIR`),
  Projects, and Results are untouched.
- **Offline test seam:** `SLS_RELEASE_API_URL` and `SLS_RELEASE_DOWNLOAD_BASE` allow tests to point
  the unmodified `curl`/checksum/install flow at owned local release archives served over loopback
  (`crates/sls-cli/tests/support/release.rs`), with isolated `HOME`, `.bashrc`, prefix, runtime, and
  Project directories. `crates/sls-cli/tests/e2e/installer.rs` adds eight process/filesystem checks
  covering packaging, dual-command install and permissions, legacy disclosure, idempotent updates
  without state relocation, tampered-checksum and missing-artifact refusals, isolated Cargo
  `--root` source installation, and a real installed-pair `move-away` Job sharing one server boot.
  `tests/support/commands.rs` is now shared at the `e2e` crate root so both `aestra.rs` and
  `installer.rs` reuse the same `Process`/`Capture`/`Workspace` fixtures without dead code.
- **Prepared locally vs. later publication:** The packaging script, release workflow, installer, and
  installation guidance in `README.md` and `docs/build-and-run.md` are prepared and verified locally.
  No release was published, no remote assets were uploaded, and no remote repository settings were
  changed; pushing a future `v*` tag is the separate step that builds and uploads the first
  `aestra-<target>.tar.gz` release assets.

### Independent review follow-up (2026-12-13)

The independent review ACCEPTED ticket 03 with no blocking findings. The substantive non-blocking
items were addressed in the working tree: split the 7-method `Sandbox` trait into `InstallerSandbox`
(3 mutating steps) and `SandboxLayout` (1 method returning the `ObservedPaths` bundle); moved
`LocalRelease::serve` into the `Served` trait; stored a shared `Target` enum on `LocalRelease` and
extended the packaging check to both `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`; gave the
stub `aestra` and `sls` executables distinct baked-in version strings; tightened failure assertions
to match the exact checksum-mismatch diagnostic and `installed ` success-line prefix; and corrected
three documentation details in `docs/build-and-run.md` (line wrap, per-archive vs. aggregated
checksum ownership, and existing-rc-file-only `PATH` append behavior).

Recorded review notes (accepted conventions / environmental context, no code change):

- **Host disk-I/O timeout during verification (environmental):** The first full `mise run ci`
  attempt failed at `test:e2e` when two unchanged `sls-server::e2e::persistence` tests hit
  `Transport(Timeout(Global))` under host disk-I/O contention (`/` at 97% usage). Both passed when
  rerun standalone, and the unchanged tree subsequently passed all 23/23 CI stages; this is recorded
  as a host/infra timing event, not a product or test-code defect in ticket 03.
- **Release metadata selection trade-off:** `install.sh` selects the archive by matching the asset
  name against the textual GitHub release API JSON (`grep`). This deliberately avoids embedding a
  JSON parser in a `curl … | sh` POSIX one-liner and fails closed: a missing or unparseable tag or
  absent target asset aborts with a nonzero exit before any file is installed.
- **Accepted test/script conventions:** Verbatim contractual CLI/installer message fragments in
  assertions, the triplicated `sha256sum`/`shasum` selection across the installer, packaging script,
  and test fixture, and multi-facet JSON observation records in the process-boundary checks follow
  the repository's existing conventions and were retained as-is.
