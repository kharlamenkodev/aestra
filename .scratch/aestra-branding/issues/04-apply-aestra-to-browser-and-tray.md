# 04: Apply Aestra to the browser and tray

**What to build:** Give browser and macOS users the same approved Aestra identity they see in the
repository and terminal. The header, page title, favicon, Graphite brand surfaces, lifecycle
messages, and tray artwork work in the installed application while existing Project and Job
interactions and functional status meanings remain usable.

**Blocked by:** 01 — Publish the Aestra repository identity; 02 — Introduce aestra with legacy
compatibility.

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). Reuse the canonical masters from
[ticket 01](01-publish-aestra-repository-identity.md) and the working primary command from
[ticket 02](02-introduce-aestra-command-with-legacy-compatibility.md), including in browser restart
instructions. A broader interface redesign is outside this ticket.

- [x] The served browser presents Aestra in the header, page title, favicon, and relevant
      product-name messages, using the approved Cell Mesh, Graphite roles, and supplied lettering.
- [x] The identity is applied to brand surfaces while preserving readable controls and meaningful
      status labels. Functional success, failure, cancellation, and readiness indicators are not
      reduced to ambiguous brand decoration or color-only signals.
- [x] Logo and favicon resources render from the embedded application with appropriate response
      content types, without external font services, installed fonts, or checkout-relative files.
      Brand imagery has appropriate accessible naming.
- [x] Project opening, Catalog browsing, server-derived Scenario previews, Job launch and
      monitoring, cancellation, and server lifecycle behavior retain their existing contracts and
      domain vocabulary. Decorative brand images do not replace real Scenario previews.
- [x] Stopped-server and other relevant lifecycle copy reference the working primary executable
      rather than proposing a command that the installed build does not provide.
- [x] The native companion uses the approved Cell Mesh template and Aestra product identity.
      Server readiness, running version, single-companion behavior, and read-only observation
      semantics remain observations of the expected shared server boot.
- [x] Updated artwork and any retained generation process agree on the new geometry. Native
      template exports preserve alpha and support operating-system light/dark recoloring.
- [x] The browser production bundle and embedded asset inventory are regenerated after the final
      frontend edit and pass the existing clean-build reproducibility check. Installed application
      branding works outside the checkout.
- [x] Existing real-browser smoke and E2E support verifies served branding and resources together
      with meaningful Project, Scenario, Job, and CLI/browser visibility behavior. Tests observe
      user-facing behavior rather than React state, CSS implementation, or SVG coordinates.
- [x] Visual checks record the actual final logo, favicon, controls, and status presentation at
      normal and small sizes. Capture at least one real branded application screenshot for the
      documentation handoff; do not substitute the approved design-book mockup.
- [ ] **PENDING (host limitation):** Record native tray appearance and accessibility acceptance on
      an eligible desktop Mac. This host is headless Linux x86_64 without AppKit or a macOS GUI, so
      the manual Mac check cannot be executed here; `aarch64-apple-darwin` cross-clippy and
      black-with-alpha asset checks are build/artwork evidence only, not native acceptance.
- [x] The numerical engine, scientific assumptions, server routes, Result ownership, and
      persistence formats remain independent of and unchanged by the presentation work.
- [x] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance separately, including changed asset-generation and test support code.

## Comments

### Implementation notes (2026-12-13)

- **Browser presentation:** `index.html` now sets `<title>Aestra</title>` and links
  `/aestra-favicon.svg` plus the multi-resolution `/aestra-favicon.ico` fallback. The sidebar is a
  Graphite Ink (`#1D2329`) surface carrying the approved dark horizontal Cell Mesh lockup (Silver
  symbol + outlined Cantarell ExtraBold Paper wordmark, rendered at 180 px wide against the 160 px
  minimum) with `alt="Aestra"`. The main workspace uses Paper (`#F6F7F9`), Ink primary text, and
  Slate (`#59636C`) secondary text. Status colors in `src/jobState.ts` were darkened so both the
  badges on their self-tints and the light surfaces clear 4.5:1 (queued `#92400e`, running
  `#1d4ed8`, succeeded `#166534`, failed `#b91c1c`, cancelled `#475569`), while dark-sidebar state
  and meta text use Silver (`#c6cdd5`) and sidebar errors use `#fca5a5`, keeping every textual
  state badge/row label and the `Unknown`/offline readiness treatments. The stopped-server copy now
  reads `Aestra server stopped` and instructs `aestra ui`.
- **Embedded assets:** Canonical copies of `aestra-logo-dark.svg`, `aestra-favicon.svg`, and
  `aestra-favicon.ico` live in `crates/sls-ui/web/public/`. `scripts/embed.mjs` gained `png` and
  `ico` media-type mappings; the regenerated `crates/sls-ui/dist/` and
  `crates/sls-ui/src/assets_generated.rs` embed six assets including the three brand files. A
  copied `target/debug/aestra` binary launched from a foreign temporary directory served `/` and all
  three brand resources with HTTP 200 and the expected image media types. `mise run ui:verify-dist`
  reproduces the committed bundle byte-for-byte.
- **Native companion:** `crates/sls-tray/assets/` now contains the canonical
  `aestra-tray-template.svg` and 36 px / 72 px black-with-alpha Cell Mesh PNGs; the superseded C3
  pinwheel SVGs and rasters were removed. `macos.rs` embeds the new PNGs with `include_bytes!`,
  keeps `setTemplate(true)` on both the status-bar icon and the header symbol (plus `labelColor`
  tint) for OS light/dark recoloring, and presents `Aestra server` and the accessibility description
  `Aestra server status`. Read-only readiness, observed `Version {version}`, single-companion lease,
  and `Stopped` exit behavior are unchanged. `cargo clippy --target aarch64-apple-darwin -p sls-tray
  -p sls-cli --all-targets --locked -- -D warnings` passes on this Linux host.
- **Retained generator:** `crates/sls-tray/assets/rasterize.py` was rewritten to parse the polygon
  subpaths and transform directly from the adjacent `aestra-tray-template.svg` and rasterize them
  with even-odd holes and 8×8 supersampling using only the Python standard library
  (`python3 -B crates/sls-tray/assets/rasterize.py`), so it cannot silently recreate the old pinwheel.
- **Tests:** Vitest checks the accessible Aestra logo and `aestra ui` restart copy; the shared
  Playwright `browse` helper asserts the `Aestra` document title and visible named logo; smoke A1
  verifies the served SVG/ICO favicon and logo URLs, media types, and decoded logo width; the Rust
  HTTP integration suite checks the embedded brand assets' content types. Project opening, Catalog,
  server-derived Scenario previews, Job monitoring, cancellation, and CLI/browser visibility specs
  continue to exercise the unchanged workflows.
- **Visual evidence:** Real screenshots of the built application (not the design-book mockup) are
  saved at `/tmp/opencode/aestra-browser-dashboard.png` (1280×800 running Job dashboard),
  `/tmp/opencode/aestra-browser-catalog.png` (server-derived Scenario previews),
  `/tmp/opencode/aestra-browser-small.png` (760×600 viewport), and
  `/tmp/opencode/aestra-icons-and-favicon.png` (180 px lockup and 16/24/32/48 px favicons on Paper
  and Ink). All three cell openings remain visible down to 16 px.
- **Native Mac acceptance — PENDING:** This Linux host cannot run AppKit or verify native light/dark
  rendering, click/open/dismiss, or VoiceOver. Desktop Mac acceptance remains pending under
  `.scratch/tray-icon/verification/macos-menu.md`.
