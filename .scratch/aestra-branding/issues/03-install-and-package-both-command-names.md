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

- [ ] Source installation provides both executable names and identifies `aestra` as primary. The
      documented source-install route is exercised in an isolated installation location.
- [ ] Prepared release archives for the supported Linux x86_64 and Apple Silicon macOS targets
      contain the promised executable names and required third-party notices. The corresponding
      build, artifact collection, and checksum preparation agree on archive names and contents.
- [ ] The installer selects available release artifacts, validates their checksums, and installs
      both command names with appropriate permissions and notices. A failed integrity check does
      not install an unverified executable or falsely report success.
- [ ] Existing user-selected install prefixes and environment-variable overrides continue to work.
      Reinstallation and updates preserve the intended command availability and do not relocate
      existing Projects, Results, or runtime configuration.
- [ ] The transition from currently published legacy archives to prepared Aestra archives is
      explicit and tested. Installer behavior and messages describe the actual installed build;
      they do not assume that an unpublished branded archive exists or promise unshipped features.
- [ ] Installation and failure guidance names the actual command available to the user. Supported
      operating-system and architecture limits remain accurate; no new platform support is claimed.
- [ ] Process/filesystem checks use owned local archives and release metadata to exercise install,
      update, selected-prefix, missing-artifact, and checksum-failure behavior without Internet
      access or modifications to the user's real shell configuration and installation.
- [ ] The installed-build checks demonstrate that both names work outside the checkout and retain
      the shared runtime and stored-work compatibility established by ticket 02. Reuse the public
      process seam; add narrowly scoped installer fixtures only where existing support is absent.
- [ ] Necessary installation guidance is updated together with the packaging change so this slice
      is independently usable and verifiable. The complete onboarding and model documentation
      remains the responsibility of the final documentation ticket.
- [ ] No release is published, remote assets uploaded, or remote repository settings changed.
      Record what is prepared locally and what still requires a later publication step.
- [ ] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance, including installer fixtures and framework boundaries, separately.
