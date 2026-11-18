# 25: Generate the wire-format preset assets

**What to build:** committed, byte-reproducible wire-format assets for the two presets —
`configuration.json` plus one JSON line per tick — generated from the committed scenario TOMLs
through the ticket-19 translation. A verification test proves the committed assets equal a
fresh regeneration. The browser later submits these directly, so no TOML parsing exists at
runtime.

**Blocked by:** [19: Extract the scenario translation](19-extract-scenario-translation.md).

**Status:** completed

> Read first: the specification's Implementation Decisions (presets section) and Further Notes
> (preset sources), `docs/science/reference/scenario/evaluation.toml` and
> `docs/examples/boresight-crossing/boresight-crossing.toml` (sources of truth — do not edit
> them), `crates/sls-scenario/src/lib.rs`, and the `generate.py` pattern in
> `docs/science/reference/scenario/`.

## Goal & non-goals

**Goal.** `crates/sls-ui/presets/move-away/{configuration.json,ticks.jsonl}` and
`crates/sls-ui/presets/perpendicular-crossing/{configuration.json,ticks.jsonl}`, produced by a
generator binary from the two committed TOMLs, plus a test that regenerates into a temporary
directory and compares byte-for-byte. "Preview equals simulation": the committed assets are
exactly what the UI submits.

**Non-goals.** No UI submission (tickets 26/27), no scenario parameterization, no new
scientific validation here (the crossing spot-checks are ticket 27), no changes to the two TOML
sources.

## Architecture

- The generator is a hidden binary target of `sls-scenario` (`sls-preset-assets`): it reads a
  TOML path, translates with the ticket-19 object, and writes `configuration.json`
  (deterministic `serde_json` serialization) and `ticks.jsonl` (one line per tick, trailing
  newline, the same lines the CLI would stream).
- The verification test lives in `sls-scenario/tests/presets.rs`: it walks the two preset
  directories (located relative to `env!("CARGO_MANIFEST_DIR")`), regenerates into a temp dir,
  and asserts byte equality plus sanity facts (kind, tick count).
- Asset sizes are large (20 000 and 30 000 lines) — that is expected and consistent with the
  already-committed TOMLs; they are data, not hand-edited code.

## Files

- `crates/sls-scenario/Cargo.toml` — add the `[[bin]]` target (name `sls-preset-assets`,
  `required-features = []`); add `clap` from the workspace for arguments.
- `crates/sls-scenario/src/bin/sls-preset-assets.rs` — new: the generator.
- `crates/sls-scenario/tests/presets.rs` — new: the verification test.
- `crates/sls-ui/presets/move-away/{configuration.json,ticks.jsonl}` — generated, committed.
- `crates/sls-ui/presets/perpendicular-crossing/{configuration.json,ticks.jsonl}` — generated, committed.
- `crates/sls-ui/web/package.json` — nothing yet; `publicDir: "../presets"` (ticket 20) already
  copies these into `dist/` at build time.
- `.taplo.toml` / `_typos.toml` — add the generated JSONL files to formatting/spelling excludes
  (JSONL is not TOML; the JSON plugin would otherwise churn or flag the files; use the existing
  exclude patterns as the model).

## Code to write

`sls-preset-assets.rs` (complete; no HTTP, no server):

```rust
//! Generates the committed wire-format preset assets from a scenario TOML document.

use std::path::{Path, PathBuf};

use sls_scenario::{ScenarioTranslator, Translation};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.len() != 2 {
        eprintln!("usage: sls-preset-assets <scenario.toml> <output directory>");
        std::process::exit(2);
    }
    let scenario = PathBuf::from(&arguments[0]);
    let output = PathBuf::from(&arguments[1]);
    let text = std::fs::read_to_string(&scenario)?;
    let translated = ScenarioTranslator.translate(&text)?;
    std::fs::create_dir_all(&output)?;
    std::fs::write(output.join("configuration.json"), serde_json::to_string_pretty(&translated.configuration)?)?;
    if let Some(ticks) = translated.ticks {
        let mut lines = ticks.join("\n");
        lines.push('\n');
        std::fs::write(output.join("ticks.jsonl"), lines)?;
    }
    Ok(())
}
```

Invocation (documented in the ticket; run once, then commit):

```sh
mise exec -- cargo run -p sls-scenario --bin sls-preset-assets -- \
  docs/science/reference/scenario/evaluation.toml crates/sls-ui/presets/move-away
mise exec -- cargo run -p sls-scenario --bin sls-preset-assets -- \
  docs/examples/boresight-crossing/boresight-crossing.toml crates/sls-ui/presets/perpendicular-crossing
```

The verification test regenerates with the same binary logic (factor the writing into a small
`WritesPresetAssets` object if needed so the test and the binary share it, or have the test call
the binary via `env!("CARGO_BIN_EXE_sls-preset-assets")` — prefer the shared object).

## Test suite

`crates/sls-scenario/tests/presets.rs` (deep suite, real files, no network):

- `reproduces_the_committed_move_away_preset_assets_byte_for_byte` (regenerate → compare both
  files; assert `configuration.kind == "link.uma-los.timeline"` and exactly 20 000 tick lines).
- `reproduces_the_committed_perpendicular_crossing_preset_assets_byte_for_byte` (same; 30 000
  tick lines; first and last frames carry the documented UE positions).

## Acceptance criteria & definition of done

- [ ] All four asset files are committed and the regeneration test passes without regeneration being needed.
- [ ] The assets' tick lines equal what `sls run --config <same toml>` would stream (the translation is shared, so this is guaranteed by construction; the test documents it).
- [ ] `mise run fmt`, `mise run lint:spelling`, and the full `mise run ci` pass locally after the last edit (exclude files per above — check the typos/dprint/taplo runs).
- [ ] EO review: the generator object and binary share one implementation; no production runtime reads TOML.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2 with zero open code
findings (S1/S2/P2 resolved; S3 recorded below; P1 satisfied by committing both the
`crates/sls-ui/presets` sources and the four `crates/sls-ui/dist` copies). The merge is `b3bcb4b`;
the final gate passed 21/21 stages with 1117/1117 instrumented tests. Recorded non-blocking
observation (S3): `PresetAssetsWriter` is a stateless unit struct — an accepted smell in this
codebase (cf. `ScenarioTranslator`); no change required. Reviewer residual limits: pipeline
inspected rather than rerun; no live `sls run` end-to-end; ticket 26/27 submission not yet
implemented.
