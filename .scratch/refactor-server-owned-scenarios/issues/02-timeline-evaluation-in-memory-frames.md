# 02: Timeline evaluation consumes in-memory tick frames

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: `crates/sls-server/src/workload/timeline.rs` (`TimelineWorkload::table`,
> `TimelineEvaluation::controlled`, `FrameContract`), `crates/sls-server/src/tick_store.rs`
> (`TickStore::reader`, `TickLines`), `crates/sls-server/src/evaluation.rs`
> (`NumericalEvaluation::evaluate`), and `crates/sls-server/src/workload/timeline_tests.rs` (the
> existing `Scenario` fixture and `rows()` helper).

## Goal & non-goals

**Goal.** The timeline evaluation loop gains an **in-memory tick-frame input alongside** the
existing job-owned `.ticks`-store input, producing byte-identical per-tick SNR results from either
source. The legacy store path keeps working unchanged.

**Non-goals.** No launch route (ticket 03). No removal of the `.ticks` store, `/ticks`, or the
legacy path (item 3 of the plan). No result-path change (item 2 of the plan). This is an _expand_
step: add the in-memory form beside the store form; remove nothing.

## Architecture

The only coupling between evaluation and storage is the tick source. Today `table()` iterates
`TickStore::reader()` (an `Iterator<Item = Result<Value, Failure>>`). Introduce a small
`TickFrames` trait so the same loop can be fed by the store _or_ by an in-memory `Vec<Value>`:

- `TickStore` implements `TickFrames` (its `reader()`), so the legacy path is a trivial coercion.
- A new `MemoryTicks<'a>(&'a [Value])` implements `TickFrames` by cloning each frame.
- `TimelineEvaluation::controlled` (and `TimelineWorkload::table`) change from `&TickStore` to
  `&dyn TickFrames`.

The per-frame body — parse `Value` into `BTreeMap<String, TickState>`, checkpoint, compute the
budget via `LinkBudget`/`TimelineReport`, append to the result store — is unchanged, so results are
identical regardless of source.

## Files

- `crates/sls-server/src/workload/timeline.rs` — add the `TickFrames` trait, `MemoryTicks`, and
  change `table` / `controlled` to take `&dyn TickFrames`.
- `crates/sls-server/src/tick_store.rs` — `impl TickFrames for TickStore<'_>` (wrap `reader()`).
- `crates/sls-server/src/evaluation.rs` — pass `&store` (coerces to `&dyn TickFrames`); no other
  change yet (the scenario path lands in ticket 03).
- `crates/sls-server/src/workload/timeline_tests.rs` — add a frame-source test alongside the existing
  store tests.

## Code to write

In `workload/timeline.rs`:

```rust
/// A source of tick frames read one at a time, in order.
pub(crate) trait TickFrames {
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure>;
}

/// In-memory tick frames (a parsed scenario), cloned one at a time.
pub(crate) struct MemoryTicks<'a> { frames: &'a [Value] }

impl TickFrames for MemoryTicks<'_> {
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure> {
        Ok(Box::new(self.frames.iter().cloned().map(Ok)))
    }
}
```

In `tick_store.rs`:

```rust
impl crate::workload::TickFrames for TickStore<'_> {
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure> {
        Ok(Box::new(self.reader()?))
    }
}
```

`TimelineWorkload::table` becomes `fn table(&self, ticks: &dyn TickFrames, results, progress)`, and
its loop changes from `for line in ticks.reader()? { … }` to
`for line in ticks.frames()? { … }`. `TimelineEvaluation::controlled` likewise takes
`ticks: &dyn TickFrames`.

`evaluation.rs` stays as-is: `TimelineWorkload::new(input).controlled(&store, &results, progress)`
compiles because `&TickStore` now coerces to `&dyn TickFrames`.

## Implementation order

1. Add `TickFrames` + `MemoryTicks`; implement for `TickStore`.
2. Switch `table` / `controlled` to `&dyn TickFrames`; confirm the legacy path compiles unchanged.
3. Add the in-memory parity unit test.
4. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Test suite

**Unit** (`workload/timeline_tests.rs`): keep every existing store-path test green (they now go
through `TickStore as TickFrames`). Add `evaluates_in_memory_frames_identically_to_the_store`: run
`controlled` once with the fixture's `.ticks` store and once with `MemoryTicks` over the same
frames, and assert the appended result rows are equal. Reuse the existing `Scenario` fixture and
`budget_of` row-normalizer.

## Acceptance criteria & definition of done

- [ ] The timeline evaluation accepts a frame source and computes the same per-tick results from the
      store and from in-memory frames.
- [ ] Existing timeline unit tests remain green (legacy store path unchanged).
- [ ] A new unit test asserts store-vs-memory result parity.
- [ ] `mise run fmt` + full `mise run ci` green.

## Review & handoff

Independent review (DeepSeek V4.1 Flash, two rounds) ended **ACCEPT** — resolved 2, open 2
(deferred), new 2 (worst severity MINOR). Committed.

Documented non-blocking items carried forward (do not silently drop):

- **P2 (LOW, deferred)** — the parity test covers raw fixture frames only; production-form parity is
  ticket 03's job via its launch/HTTP test.
- **P3 (LOW, deferred)** — in-memory frame failures are still labeled `EvaluationFailure::TickStore`;
  reconcile the error category in ticket 03.
- **N1 (MINOR)** — `Scenario::memory_rows()` duplicates `rows()`; consolidate into one observation
  behavior fed a `&dyn TickFrames` before or with ticket 03.
- **N2 (LOW)** — `MemoryTicks` has no constructor and is not re-exported; ticket 03's sketch calls
  `crate::workload::MemoryTicks::new(...)` and will not compile until a constructor + re-export are
  added.
