# Aestra branding and public-facing project presentation

Status: ready-for-agent

Design approved: 2026-12-13. The user selected Aestra, the Cell Mesh symbol, the Graphite palette,
and the final design book. Testing boundaries were explicitly confirmed on the same date:
installed-executable and installer behavior, the real served browser, and visual inspection of
exports and native tray appearance. No new numerical-engine test seam is needed.

This specification publishes the agreed implementation scope. Publishing it does not implement the
branding, rename the installed executable, change GitHub settings, or publish a release.

## Problem Statement

A wireless researcher or telecom engineer evaluating the project cannot quickly understand its
identity, install it, and see which network functions and models are actually implemented. The
project presents several different SLS identities across its repository, browser, and native tray,
while the README lacks a coherent visual introduction and reproducible first-use presentation.

Some public documentation describes an older browser-only, single-UE product and underrepresents
the implemented CLI and PDSCH delivery behavior. This makes the project harder to evaluate and
creates uncertainty about what works today versus what is intended for the future.

The user wants a recognizable Aestra identity that also feels natural as a terminal command. The
identity must accommodate a broader 5G NR system-level simulator, with downlink described as a
limitation of the current version rather than the permanent purpose of the project.

## Solution

Apply the approved Aestra identity consistently to the repository, browser, CLI, installer, release
packaging, and macOS tray artwork. Use the Cell Mesh symbol, solid Cantarell lettering, and the
Graphite palette, with reusable vector and bitmap assets and concise usage guidance.

Make `aestra` the primary executable and documentation spelling while retaining `sls` as a
compatibility alias. Preserve existing Projects, Jobs, Results, runtime configuration, and scripts.

Rework the README and installation guidance around a clear description, installation, a reproducible
first Job, implemented functions and models, real application and Result imagery, current limits,
and explicitly planned future capabilities. Keep the numerical engine independent of presentation
and distribution concerns.

## User Stories

1. As a wireless researcher, I want the project identified as Aestra, so that I can recognize and refer to it consistently.
2. As a telecom engineer, I want a clear one-sentence purpose, so that I can judge whether the simulator fits my experiments.
3. As a terminal user, I want the name to read naturally before a command such as `run`, so that everyday use feels concise and coherent.
4. As a prospective user, I want the identity to describe wireless network experimentation broadly, so that the name remains appropriate as the simulator grows.
5. As a prospective user, I want downlink-only operation identified as a current-version limitation, so that I understand the present scope accurately.
6. As a radio engineer, I want a precise list of implemented antenna and array models, so that I can evaluate the supported calculations.
7. As a radio engineer, I want orientation and beam-steering support explained, so that I understand the modeled geometry.
8. As a radio engineer, I want the propagation assumptions documented, so that I can distinguish deterministic UMa LOS calculations from richer channel models.
9. As a radio engineer, I want received power, thermal noise, and SNR coverage explained, so that I understand the link-budget outputs.
10. As a radio engineer, I want the PDSCH BLER, seeded delivery, traffic, and goodput behavior described, so that I can assess the implemented delivery abstraction.
11. As a radio engineer, I want the independent multi-UE evaluation boundary explained, so that I do not mistake it for shared scheduling or interference simulation.
12. As a prospective user, I want uplink, broader 3GPP network functions, and richer propagation separated as future direction, so that I do not rely on unimplemented features.
13. As a new user, I want a prominent installation route for supported prebuilt platforms, so that I can start without building the development environment.
14. As a developer, I want an accurate source-install route, so that I can build and install the executable myself.
15. As an existing user, I want the installer to respect my selected installation location, so that the branding update does not disrupt my setup.
16. As an existing user, I want the `sls` command to remain usable, so that my scripts continue to work after Aestra becomes the primary name.
17. As a terminal user, I want both executable names to operate on the same Projects and shared server, so that the rename does not split my work across separate installations.
18. As an existing user, I want my stored Jobs, Results, and runtime configuration preserved, so that I can continue previous experiments without migration surprises.
19. As a scripting user, I want existing flags, structured output, and exit semantics preserved, so that a cosmetic rename does not change automation behavior.
20. As a new user, I want help and lifecycle messages to use Aestra consistently, so that installation instructions and actual command output agree.
21. As a new user, I want a short first-use walkthrough using a real Catalog Scenario, so that I can create a Project and finish a Job successfully.
22. As a terminal user, I want the browser and CLI workflows documented together, so that I can choose either frontend for the same shared engine.
23. As a Result consumer, I want the location and offline plotting of a completed Result explained, so that I can inspect actual measurements.
24. As a Result consumer, I want optional plotting dependencies distinguished from simulation requirements, so that installation guidance does not imply unnecessary runtimes.
25. As a repository visitor, I want a recognizable logo and clear introduction at the top of the README, so that I can understand the project quickly.
26. As a repository visitor, I want useful build and license badges, so that I can find project status and distribution terms easily.
27. As a repository visitor, I want an actual application screenshot, so that I can see the implemented user experience.
28. As a researcher, I want a worked Scenario and a real Result plot, so that I can evaluate the project through reproducible evidence.
29. As a researcher, I want example Results identified by their configuration and Provenance, so that the presentation remains scientifically interpretable.
30. As a repository maintainer, I want a prepared social preview and concise description and topics, so that GitHub presents the same project identity as the application.
31. As a browser user, I want the header, page title, favicon, and relevant messages to use Aestra, so that the application matches its documentation.
32. As a browser user, I want functional status indicators to retain clear meanings, so that the neutral brand palette does not obscure Job and server states.
33. As an accessibility user, I want brand imagery to have appropriate accessible names and readable text, so that visual branding does not make the product harder to use.
34. As a macOS user, I want the tray symbol and menu identity to match Aestra, so that I can recognize the shared server outside the browser.
35. As a macOS user, I want native template artwork to work in light and dark appearances, so that the tray icon remains legible.
36. As a brand contributor, I want the approved Cell Mesh geometry retained, so that the identity does not drift between applications.
37. As a brand contributor, I want horizontal, stacked, symbol-only, and wordmark variants, so that I can choose an appropriate composition for each surface.
38. As a brand contributor, I want light, dark, black, and white versions, so that the logo can be reproduced consistently on different backgrounds.
39. As a brand contributor, I want scalable SVG masters with outlined lettering, so that logos render correctly without installed fonts.
40. As a brand contributor, I want PNG exports and browser-compatible icons, so that I can use the identity in applications that do not accept SVG.
41. As a brand contributor, I want exact Graphite color roles and values, so that visual treatments remain consistent.
42. As a brand contributor, I want clear-space and minimum-size guidance, so that the three cell openings remain recognizable.
43. As a brand contributor, I want the chosen typography and its license supplied, so that supporting designs remain consistent and distributable.
44. As a maintainer, I want one canonical collection of brand masters, so that derived client and release assets can be updated predictably.
45. As a maintainer, I want embedded application assets to work outside a source checkout, so that installed executables do not depend on development files.
46. As a maintainer, I want the committed browser bundle regenerated from the branded sources, so that source and shipped assets agree.
47. As a maintainer, I want branding changes confined to presentation, documentation, and distribution boundaries, so that physical calculations remain independent.
48. As a maintainer, I want acceptance checks through the existing installed-executable and browser boundaries, so that tests cover user-observable behavior.
49. As a maintainer, I want the complete local CI gate run after the final implementation edit, so that the change meets the repository's verification requirements.
50. As a maintainer, I want design-standard review reported separately from automated checks, so that a passing pipeline is not mistaken for Elegant Objects or Angry Tests compliance.
51. As a project owner, I want the final diff, screenshots, and asset locations presented for review, so that I can assess the completed branding implementation.
52. As a project owner, I want release preparation separated from actual publication, so that approving implementation does not silently publish a release or rename the remote repository.

## Implementation Decisions

### Identity and visual authority

- The selected name is **Aestra**. Use title case for the display name and lowercase `aestra` for
  the primary command. Earlier SLS, Spectra, and alternate-name studies are superseded as branding
  directions; `sls` remains an intentional compatibility spelling.
- The selected symbol is **Cell Mesh**: the three-cell geometry in the approved design book and
  supplied masters. Preserve its proportions, arrangement, cell openings, and flat treatment.
- The selected palette is **Graphite**, with these roles:
  - Graphite Ink: **#1D2329**, primary dark surface and primary text on light surfaces.
  - Paper: **#F6F7F9**, primary light surface and primary text on dark surfaces.
  - Silver: **#C6CDD5**, symbol and brand accent on dark surfaces.
  - Slate: **#59636C**, symbol and secondary text on light surfaces.
- Dark lockups pair Silver with a Paper wordmark; light lockups pair Slate with an Ink wordmark.
  Black and white masters support single-color reproduction. Do not introduce gradients, glows,
  or a new accent palette into the core identity.
- The wordmark and brand headlines use **Cantarell ExtraBold, weight 800**. Supporting brand prose
  uses Cantarell Regular or Bold. Interface text may retain a system sans-serif stack; commands,
  identifiers, units, and numerical values use the system monospace stack.
- Logo SVGs contain outlined lettering and do not require a font download or installed font.
  Preserve the supplied font notices and SIL Open Font License when distributing font files.
- Follow the design book's construction grid, supplied lockup gap, and minimum clear space. The
  reference x-unit is 12 units on a 100-unit symbol field. Screen minimums are 24 px for the normal
  standalone symbol, 160 px width for the horizontal logo, and 480 px width for a descriptor lockup.
  Use the dedicated 16 px favicon export below the ordinary symbol minimum.
- Functional status colors are distinct from brand colors. Retain meaningful state labels and
  readable controls; adopting Graphite does not make success, failure, cancellation, or server
  readiness ambiguous.

### Asset system and reuse

- Add one canonical brand collection with horizontal and descriptor lockups, stacked lockups,
  symbol-only and wordmark variants, application icons, favicons, native tray templates, and the
  GitHub social preview. Include SVG masters and suitable PNG exports; provide ICO for browser
  compatibility and black-with-alpha native template exports.
- The GitHub social image is 1280 by 640 px. Provide light, dark, black, and white variants where
  appropriate to the asset rather than requiring users to recolor or reconstruct the logo.
- Record palette roles, typography, asset usage, spacing, sizing, and font licensing in a concise
  repository brand guide. The approved design book is the visual reference for implementation.
- Keep derived browser, tray, and distribution assets traceable to those masters. Update any
  retained artwork-generation instructions or generators affected by the new geometry, so they
  cannot silently recreate the old symbol.
- Embed runtime application assets in the built executable or its existing embedded asset bundle.
  An installed executable must not look up fonts, logos, or icons in the source checkout or an
  author-specific home directory.

### CLI identity, installation, and compatibility

- Make `aestra` the primary installed executable and the name used in new help, documentation,
  browser restart instructions, and release presentation. Retain `sls` as a compatibility alias
  over the same command implementation, rather than maintaining a second frontend implementation.
- Preserve the current command surface, flags, structured output contracts, and Job outcome exit
  semantics. Update visible product naming without silently renaming machine-readable fields or
  changing scientific Provenance.
- Both executable names use the existing Project store, runtime discovery, shared-server
  lifecycle, and persisted Jobs and Results. Preserve existing environment-variable overrides and
  user-selected installation locations. The rebrand does not create a second server identity,
  migrate stored Projects, or require users to recreate their experiments.
- Update the installer, source-install route, release build, archive contents, checksums, and
  bundled license notices together so that the documented executable is actually installed and
  the legacy spelling remains available. Preserve existing integrity checks and supported targets.
- Prebuilt support remains the currently supported Linux x86_64 and Apple Silicon macOS targets;
  this work does not establish a new operating-system or architecture support promise.
- Distinguish release preparation from published availability. Documentation must not imply that
  a newly named prebuilt artifact has already been published when only the packaging change exists.
- Internal crate, storage, and protocol identifiers need not be renamed for visual consistency.
  Prioritize public identity and compatibility over a mechanical replacement of every SLS token.

### Browser and native companion

- Apply the approved logo, favicon, page title, header treatment, and relevant product-name copy
  to the browser frontend. Adapt brand surfaces to Graphite while retaining the existing layout,
  interactions, and clear functional status meanings.
- Preserve the canonical Project, Catalog, Scenario, Scenario preview, Job, Result, and Provenance
  vocabulary. A Scenario preview remains the server-derived geometry depiction; it is not replaced
  with decorative brand imagery.
- Update the macOS companion's artwork and product identity while preserving its lifecycle and
  read-only relationship to the shared server. Its running version and status remain observations
  of the server, not values invented by the new presentation.
- Regenerate the committed frontend distribution and its embedded asset inventory after the final
  browser change. Browser and tray assets must load from installed builds outside the checkout.
- This is a branding pass, not a broader interface redesign or a change to Job execution behavior.

### Repository presentation and documentation

- Use this purpose statement: **A Rust-based 5G NR system-level simulator for reproducible wireless
  network experiments.** The accompanying tagline may use **Reproducible wireless network
  experiments.**
- Introduce the README with the approved logo, the purpose statement, useful build and license
  badges, and clear navigation. Follow with installation and first use, implemented models and
  functions, a real Scenario and Result example, current limitations, future direction, and
  development and contribution guidance.
- Document both the browser and the CLI as first-class frontends over the same shared loopback
  server. Do not preserve obsolete claims that the CLI has been retired or that the browser is the
  only user surface.
- Include a reproducible first-use flow: install, initialize or open a Project, inspect the Catalog,
  launch a bundled Scenario as a Job, inspect completion, and locate or plot its Result. Explain
  the optional external plot renderer separately from ordinary simulation requirements.
- Document implemented antenna element and rectangular-array patterns, orientation, geometric
  steering, deterministic UMa LOS path loss, received power, thermal noise, SNR, slot-aligned
  trajectories, independent multi-UE links, PDSCH AWGN BLER lookup, seeded delivery outcomes,
  constant-bitrate traffic, and delivered goodput at their actual supported boundaries.
- Clearly state current limits: downlink only, one gNodeB, independently evaluated UE links, fixed
  bundled Scenarios, bounded generated PDSCH curve coverage, and the absence of shared scheduling,
  interference/SINR, a full protocol stack, and richer fading or NLOS channel behavior. Do not imply
  arbitrary Scenario authoring or unsupported channel families are available.
- Describe uplink, broader 3GPP network functions, and richer propagation as future direction.
  Do not convert that direction into a shipped capability, a delivery date, or a full 3GPP
  conformance or calibration claim.
- Use an actual screenshot from the implemented branded browser and a real, reproducible Result
  plot. The approved book's interface and Job values are design mockups, not evidence of shipped
  behavior or numerical results. Retain units, configuration, and Provenance context for the real
  example.
- Update installation and build/run guidance alongside the README so the entry points, supported
  platforms, dependencies, and Result workflow agree. Historical specifications and superseded
  ADRs remain historical records rather than being rewritten to suggest the past implementation
  never existed.
- Supply the social preview, a ready-to-use GitHub description, and relevant repository topics.
  The current repository address is not renamed as part of this specification.

### Architecture and delivery boundary

- Preserve the accepted decisions for server-owned Scenarios, internal ingredient stages,
  job-owned CSV Results, and the CLI as a first-class frontend alongside the browser.
- Add no numerical-engine dependency on UI assets, fonts, browser libraries, server behavior, or
  packaging. Do not change physical assumptions, equations, numerical fixtures, model revisions,
  Result fields, HTTP routes, persistence formats, or Job execution semantics for branding.
- Results remain self-describing CSV artifacts read from the server filesystem for offline
  processing; the rebrand does not add Result downloads or plotting behavior to HTTP endpoints.
- Deliver the implementation diff, actual screenshots, asset inventory, compatibility notes, and
  verification results for review. Actual release publication and remote repository operations
  remain separate from this implementation.

## Testing Decisions

### Confirmed acceptance boundaries

The user explicitly approved the existing installed-executable and installer boundary, the real
served-browser boundary, and visual checks for exported artwork and native tray appearance.
No new numerical-engine test seam is required. Prefer these public boundaries over new production
interfaces or tests of internal rendering and dispatch details.

1. **Installed executable and installer behavior.** Exercise the actual built or installed
   executables in isolated temporary locations, outside the source checkout. Verify that both
   command names are available and preserve the public command contract, the same Project and
   server discovery, Job outcome semantics, and existing stored work. Exercise installer and
   archive behavior through this same process/filesystem boundary with owned local artifacts;
   automated tests must not depend on Internet access. Prior art includes executable invocation
   and CLI contract checks, installed-build server readiness and shutdown checks, companion
   lifecycle checks, and offline plotting E2E tests. Reuse those harnesses; add a narrowly scoped
   installer fixture only where existing process support does not already cover it.
2. **Real served browser.** Extend the established browser smoke and E2E workflows over the
   real embedded frontend and owned server. Verify observable title and branding, usable logo and
   favicon resources, accessible naming, Project opening, Scenario selection, Job monitoring,
   lifecycle copy, and compatibility with CLI-controlled work. Prior art includes the served-UI
   first-run smoke, server restart and recents checks, CLI/browser visibility, Scenario execution,
   dashboard identity, and shutdown behavior. Verify resource loading and behavior rather than
   React state, CSS class implementation, or SVG path strings.
3. **Visual and native acceptance.** Review the actual final assets against the approved design
   book at normal and small sizes, on light and dark surfaces, and in monochrome. Check logo
   proportions, openings, spacing, typography, transparency, exported dimensions, and readable
   palette roles. Inspect native tray appearance on an eligible desktop Mac. Headless checks or
   cross-compilation must not be reported as native appearance or accessibility acceptance.

### What makes a good test

- Every automated check must distinguish an externally observable failure: a missing command,
  broken legacy invocation, split Project or server discovery, missing embedded resource, unreadable
  browser branding, changed machine output, or an installer that fails to install its promised
  executable. Do not mirror asset coordinates or add tests for trivial accessors and constructors.
- Keep existing scientific references independent and unchanged. Run the existing numerical checks
  as part of the full gate; do not introduce new engine seams or fabricate new reference values
  merely to test a product rename.
- Follow Elegant Objects and Angry Tests for changed tests and support code: composed fixtures,
  useful single assertions, immutable collaborators, isolated resources, clear failure diagnostics,
  and existing execution classifications. Passing Clippy or tests is not a design-standard waiver.
- Documentation validation must include actual command walkthroughs and the real Scenario/Result
  example, plus applicable formatting, spelling, and link/resource checks. Do not present a mockup
  or a successful image render as proof that the documented installer and commands work.

### Required completion gate

- After the final source, test, fixture, build, or tooling edit, run the complete local
  `mise run ci` pipeline. Its versioned pipeline and test configuration remain the source of truth.
  A subset, earlier run, or hosted result does not replace this gate.
- Fix failures and rerun after the final retained edit. Report the result and any failed stage or
  execution blocker explicitly; do not claim verification when execution is blocked.
- Verify that the committed frontend bundle reproduces from source through the existing pipeline
  stage. Review EO and Angry Tests compliance separately and report any unresolved issue.
- Record the host limits of native tray validation. A passing portable pipeline can coexist with
  a clearly identified pending manual Mac appearance check; it cannot substitute for that check.

## Out of Scope

- Implementing uplink, additional 3GPP network functions, new physical channels, richer propagation,
  interference, scheduling, adaptive radio behavior, or any other new numerical capability.
- Changing the numerical engine, scientific assumptions, reference fixtures, model revisions,
  persisted Project or Result formats, public server API, or Job execution semantics.
- Broadly redesigning the browser, adding browser Result plotting, or replacing real Scenario
  previews with brand illustrations.
- Renaming every internal crate, protocol identifier, environment variable, or storage location.
- Removing the legacy `sls` command, breaking existing scripts, or forcing stored-work migration.
- Expanding supported operating systems or treating unexecuted native Mac checks as accepted.
- Publishing a release, uploading remote assets, changing remote GitHub settings, or renaming the
  remote repository. Prepare the required artifacts and metadata for those later actions.
- Selecting another project name, reopening the logo or palette interview, trademark registration,
  or a formal legal clearance opinion.
- Decomposing the feature into implementation tickets as part of this spec-publication task.

## Further Notes

### Approved design evidence

The following attachments are copies of the final user-approved artifacts. Their bytes are
preserved so implementation does not depend on a temporary preview or another thread's storage:

- [Aestra design book v1.0, ten-page PDF](design/Aestra-Design-Book-v1.pdf).
- [Complete brand kit v1.0](design/Aestra-Brand-Kit-v1.zip), including outlined SVG masters, PNG and
  ICO exports, an editable HTML book, color definitions, fonts and license notices, and the asset
  inventory.
- [Design book overview](design/design-book-overview.png).
- [Color and typography tokens](design/color-tokens.json).
- [Attachment checksums](design/attachments.sha256).

The user approved the final Cell Mesh / Graphite book before requesting the final implementation
plan and this specification. Aestra was selected after preliminary name-occupancy and trademark
discussion; the visual approval does not constitute a legal clearance opinion. Earlier teal,
alternate-symbol, and alternate-name studies are not competing implementation requirements.

The approved book is a design handoff. Its proposed `aestra` commands and application examples do
not assert that the current checkout already installs that executable or presents the new UI.
The browser screenshot and scientific Result example required for the README must come from the
eventual implemented product.

### Repository context

- [Domain glossary](../../GLOSSARY.md).
- [Server-owned Scenarios](../../docs/adr/0001-server-owned-scenarios.md).
- [Job-owned CSV Results](../../docs/adr/0002-csv-results-polymorphic-output-seam.md).
- [Internal ingredient stages](../../docs/adr/0004-ingredient-stages-internal.md).
- [Server-derived Scenario previews](../../docs/adr/0005-server-derived-scenario-previews.md).
- [CLI as a first-class frontend](../../docs/adr/0006-cli-first-class-frontend.md).
- [Contribution policy](../../CONTRIBUTING.md) and [development workflow](../../docs/development.md).
- [Local issue tracker](../../docs/agents/issue-tracker.md) and
  [canonical triage labels](../../docs/agents/triage-labels.md).

Publish implementation tickets separately if requested later; this document is the feature contract.
