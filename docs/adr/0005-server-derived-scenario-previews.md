# Server-derived scenario previews for the catalog picker

Status: accepted for catalog metadata; browser presentation superseded by ADR-0007

The browser's New Simulation modal listed scenarios as text-only cards, so a user could not see
what a scenario did before launching it. We now have the server derive a **scenario preview** from
its own parsed scenario TOML — the fixed gNodeB and the per-tick UE positions, downsampled to at
most 120 uniformly-sampled frames (first and last always included) at catalog parse time — and
serve it as a `preview` field on `GET /v1/scenarios`, replacing the free-text `trajectory` key. The
browser renders each preview as a plan-view SVG (tower marker, moving UE dot(s), link line), looped
continuously but reduced to a static final frame under `prefers-reduced-motion`.

## Considered options

- **Client-hardcoded trajectories** reconstructed from the `trajectory` key: no server change, but it
  duplicates scenario knowledge in the browser and silently drifts when a scenario's TOML changes.
- **Static bundled animation assets** (Lottie/GIF/SVG): fastest, but hand-authored and decoupled from
  the actual scenario. Rejected because the spec's "preview equals simulation" intent favours a
  single source of truth.

## Consequences

- The `trajectory` metadata field is removed from the catalog payload; `tags` still carry the
  `boresight-crossing` / `multi-ue` hints the preview cannot show statically.
- Preview derivation lives in the server layer (`sls-server`), not the numerical engine, so the
  engine stays independent of presentation concerns.
- The full TOML and tick stream still never leave the server (ADR-0001); the preview is bounded
  catalog metadata in service of letting a user choose.
