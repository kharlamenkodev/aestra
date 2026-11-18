# 19: Extract the scenario translation into a reusable crate

**What to build:** the TOML → (static configuration JSON + JSON-line tick frames) translation
moves out of the CLI's submission path into a small new crate `sls-scenario`, so the preset
asset generator (ticket 25) and the CLI share one implementation. CLI behavior is byte-identical.

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: `crates/sls-cli/src/submission.rs` (the whole file — `tick_lines`, `finite`,
> `stream_ticks`, `execute`), `crates/sls-cli/src/lib.rs` (module declarations),
> `crates/sls-cli/Cargo.toml`, `Cargo.toml` (workspace members), and
> `docs/standards/elegant-objects.md`.

## Goal & non-goals

**Goal.** A public `sls-scenario` library crate exposing: parse a TOML scenario document,
reject a timeline without `[[ticks]]`, reject non-finite tick numbers, and produce (a) the
static configuration value with ticks removed and (b) one JSON line per tick frame. The CLI
routes its submission through this crate and keeps every existing test green without editing a
single assertion.

**Non-goals.** No HTTP, no job submission, no server contact, no new scientific behavior, no
renaming of the wire formats, no change to error wording visible to users.

## Architecture

Translation is pure: `toml::Value` in, `serde_json::Value` + `Vec<String>` out. The CLI keeps
everything client-specific (`stream_ticks` with `X-Tick-Count`, project open, job admission,
wait polling) in `submission.rs`; only the document translation moves. The new crate depends on
`toml` and `serde_json` only.

## Files

- `crates/sls-scenario/Cargo.toml` — new library crate (`edition = "2024"`, private,
  dependencies `toml = "1.2"`, `serde_json` with `float_roundtrip` from the workspace).
- `crates/sls-scenario/src/lib.rs` — new: the translation objects.
- `Cargo.toml` — add `crates/sls-scenario` to workspace members.
- `crates/sls-cli/Cargo.toml` — add the `sls-scenario` path dependency.
- `crates/sls-cli/src/submission.rs` — delegate to `sls_scenario`; keep `stream_ticks` and the
  HTTP sequence here.
- `mise.toml` — add `sls-scenario` to the crate lists of the per-crate loops in `test:unit` and
  `test:integration` (the loops were introduced by ticket 32; both stages must cover the new
  crate's tests).

## Code to write

`crates/sls-scenario/src/lib.rs`:

```rust
//! Translation of a TOML scenario document into the wire submission shapes.

use toml::Value;

/// One translated scenario: the static configuration and, for timelines, one line per tick.
#[derive(Debug, PartialEq)]
pub struct Translated {
    pub configuration: serde_json::Value,
    pub ticks: Option<Vec<String>>,
}

/// Translates a TOML scenario document without contacting anything.
pub trait Translation {
    fn translate(&self, text: &str) -> Result<Translated, Box<dyn std::error::Error + Send + Sync>>;
}

/// Translates scenario documents using the pinned TOML and JSON rules.
pub struct ScenarioTranslator;

impl Translation for ScenarioTranslator {
    fn translate(&self, text: &str) -> Result<Translated, Box<dyn std::error::Error + Send + Sync>> {
        let mut configuration: Value = toml::from_str(text)?;
        let timeline = configuration.get("kind").and_then(Value::as_str) == Some("link.uma-los.timeline");
        let ticks = if timeline {
            match configuration.as_table_mut().and_then(|table| table.remove("ticks")) {
                Some(ticks) => Some(ticks),
                None => return Err("timeline configurations require a [[ticks]] array".into()),
            }
        } else {
            None
        };
        let lines = match &ticks {
            Some(ticks) => Some(tick_lines(ticks)?),
            None => None,
        };
        Ok(Translated { configuration: serde_json::to_value(configuration)?, ticks: lines })
    }
}

fn tick_lines(ticks: &Value) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let frames = ticks.as_array().ok_or("timeline ticks must be a TOML array")?;
    let mut lines = Vec::with_capacity(frames.len());
    for frame in frames {
        finite(frame)?;
        lines.push(serde_json::to_string(frame)?);
    }
    Ok(lines)
}

fn finite(value: &Value) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match value {
        Value::Float(number) => {
            if !number.is_finite() { Err("tick frames must not contain NaN or Infinity".into()) } else { Ok(()) }
        }
        Value::Array(items) => items.iter().try_for_each(finite),
        Value::Table(table) => table.values().try_for_each(finite),
        _ => Ok(()),
    }
}
```

Move the body of the CLI's `tick_lines`/`finite`/TOML handling into the above **verbatim** — do
not reword any error message; the existing tests pin them. Then in
`crates/sls-cli/src/submission.rs`, `Submission::execute` becomes:

```rust
let text = std::fs::read_to_string(self.configuration)?;
let translated = sls_scenario::ScenarioTranslator.translate(&text)?;
// unchanged HTTP sequence: open project, POST jobs with translated.configuration,
// then self.stream_ticks(path, lines.len() as u64, lines) when translated.ticks is Some
```

Keep the existing `stream_ticks` and the wait/detach logic untouched. Change `mod submission;`
to `pub mod submission;` in `sls-cli/src/lib.rs` only if ticket 25 needs it (it does not — the
generator lives in `sls-scenario`; leave visibility as is).

## Test suite

- `crates/sls-scenario/src/lib.rs` unit tests (mirror the existing `submission.rs` tests so the
  behavior is pinned at the new boundary): `rejects_nonfinite_tick_frames_before_any_submission`,
  `rejects_a_timeline_configuration_without_ticks_before_any_submission`,
  `serializes_each_tick_frame_to_one_json_line`, `translates_a_static_configuration_without_ticks`.
- `crates/sls-cli/src/submission.rs` existing unit tests: **must pass unchanged** — no edits to
  their bodies or names; that is the byte-identical guarantee.
- `crates/sls-cli/tests/e2e/timeline.rs` and the smoke timeline scenario: unchanged and green.

## Acceptance criteria & definition of done

- [ ] `sls run --config` behavior is unchanged: same admission, same tick stream, same errors.
- [ ] The new crate passes its tests; the existing CLI submission tests pass unmodified.
- [ ] `mise run fmt` plus the full `mise run ci` are green locally after the last edit (coverage gates apply to the new crate too — keep it to the functions above).
- [ ] EO review: objects bind only, behavior on the trait, no statics or utility namespaces.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash in one read-only round; ACCEPT with zero findings. The merge is `3f6a3e2`;
the final gate passed 21/21 stages with 1093/1093 instrumented tests and 100% line coverage for
the new crate. Accepted deviations, both consistent with the ticket's own rules: the original
`timeline ticks must be finite numbers` message was retained (the ticket forbids rewording and the
unchanged CLI test pins it), and one minimal public-boundary integration test was added so the
`sls-scenario` entry in the `test:integration` per-crate loop satisfies the no-tests rule.
