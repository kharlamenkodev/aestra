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

- [ ] The README presents the approved logo and purpose, useful build and license badges, and
      clear navigation. Its flow covers installation and first use, implemented models and
      functions, a real example, current limitations, future direction, and contribution guidance.
- [ ] Installation and build/run guidance agree with the actual installer, source-install route,
      supported targets, dependencies, executable names, and compatibility behavior. Prepared
      artifacts are distinguished from releases actually published for download.
- [ ] A first-use walkthrough is executed through the documented public commands and application:
      initialize or open a Project, inspect the Catalog, launch a bundled Scenario as a Job, inspect
      completion, and locate or plot the Result. Both browser and CLI are described as first-class
      frontends over the same shared loopback server.
- [ ] The Result workflow explains the job-owned self-describing CSV and offline plotting through
      a Plot spec, with the optional plot renderer separated from ordinary simulation requirements.
      Documentation does not invent an HTTP Result download or browser plotting capability.
- [ ] Include an actual screenshot of the implemented branded browser and a plot generated from a
      real Result of a documented bundled Scenario. Record enough configuration, units, and
      Provenance to reproduce and interpret the example; design mockups and fabricated Job values
      are not presented as product or scientific evidence.
- [ ] Implemented coverage is accurately described: element and rectangular-array patterns,
      orientation, geometric steering, deterministic UMa LOS path loss, received power, thermal
      noise, SNR, slot-aligned trajectories, independent multi-UE links, PDSCH AWGN BLER lookup,
      seeded delivery, constant-bitrate traffic, and delivered goodput at their supported bounds.
- [ ] Current limitations are explicit: downlink only, one gNodeB, independently evaluated UE
      links, fixed bundled Scenarios, bounded generated PDSCH curve coverage, and the absence of
      shared scheduling, interference/SINR, a full protocol stack, and richer fading or NLOS
      behavior. Do not imply arbitrary Scenario authoring or unsupported physical channels work.
- [ ] Uplink, broader 3GPP network functions, and richer propagation are labeled future direction.
      Downlink is a current-version limitation, not the permanent project identity. No delivery date
      or claim of full 3GPP conformance or calibration is invented.
- [ ] Relevant public documentation drops obsolete browser-only, retired-CLI, and single-UE claims.
      Historical specifications and superseded architecture decisions remain historical records
      rather than being rewritten to conceal the previous product state.
- [ ] README imagery, badges, guide links, installation examples, and prepared GitHub metadata
      resolve and agree with the approved identity. Verify light/dark rendering and preserve the
      existing distribution-license information and font notices.
- [ ] The work changes presentation and documentation only where needed for the approved feature;
      the numerical engine, scientific fixtures, Result fields, HTTP contracts, persisted work,
      and shared-server semantics remain preserved.
- [ ] Run applicable formatting, spelling, link/resource, and actual command-walkthrough checks.
      Run the complete local `mise run ci` gate on the final combined candidate after the final
      retained source, test, fixture, build, or tooling edit; fix failures and report the exact
      result or execution blocker. This final verification supplements the earlier tickets' gates.
- [ ] Review EO and Angry Tests compliance separately. Clearly identify any pending native Mac
      appearance check and its host limitation without presenting portable checks as native proof.
- [ ] Present the final implementation diff, real screenshots, asset inventory and locations,
      command-compatibility notes, documented example, and verification results for review. Actual
      release publication, remote uploads/settings changes, and remote repository renaming remain
      outside this handoff.
