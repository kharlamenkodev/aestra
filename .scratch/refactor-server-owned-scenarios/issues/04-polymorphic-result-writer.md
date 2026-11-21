# 04: Polymorphic result writer (CSV)

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-server/src/export.rs` — `Column`, `ColumnKind`, `Csv`, `CsvEncoding`, `Reading`
>   (the CSV encoding you will reuse), `StoredRow`, `TimelineTable::columns` (the timeline
>   flattening, left alone this ticket).
> - `crates/sls-server/src/export/tests.rs` — the existing CSV-encoding tests you build on.
> - `crates/sls-server/src/result_store.rs` — `appender`/`sync`/`discard` + `sync_parent`, the
>   durability discipline this module mirrors.
> - `crates/sls-server/src/lib.rs` — where the new `mod result_writer;` goes.
> - `docs/adr/0002-csv-results-polymorphic-output-seam.md` — the decision this implements.
> - `GLOSSARY.md` — `Result`, `Provenance`, `Job`.

## Goal & non-goals

**Goal.** Introduce a result-writing contract (a trait) whose behavior is to write **one job
result**, with a single CSV implementation. The CSV is self-describing: a metadata section carrying
the run's provenance and resolved configuration, then a unit-bearing column header, then one row per
tick — appended one row at a time so memory stays bounded. The contract is shaped so a second format
can be added later without touching the evaluation.

**Non-goals.** No evaluation change (ticket 05). No endpoint removal (ticket 05). Nothing in
production calls the writer yet — this is an _expand_ step: pure addition, no behavior change. The
JSON-Lines result store and the timeline flattening are untouched.

## Architecture

The writer is a new `result_writer` module, generic over the table it writes. It takes two
self-describing metadata values (provenance + resolved configuration) and the ordered `Column`s
(with their units), then accepts one column-aligned `Vec<Value>` per row. It reuses the existing CSV
encoding (`Csv` / `CsvEncoding` / `Reading`) so the header and row bytes are byte-identical to what
the current `/export` CSV produced — this is the parity anchor (ticket 05 verifies it).

The trait is **session-shaped** (open → row → finish), mirroring `ResultStore`'s `appender` →
`append` → `sync`, so the evaluation can keep its per-tick loop and cancellation checkpoint exactly
as it is today (ticket 05):

```rust
pub(crate) trait ResultSession {
    fn row(&mut self, values: &[Value]) -> Result<(), Failure>;
    fn finish(&mut self) -> Result<(), Failure>;
}

pub(crate) trait ResultWriter {
    fn open(&self, path: &Path, provenance: &Value, configuration: &Value,
            columns: &[Column]) -> Result<Box<dyn ResultSession>, Failure>;
}
```

**CSV layout (a decision this ticket pins — ticket 05's parity test reads it back):**

```
# provenance: <compact JSON, no newlines>\r\n
# configuration: <compact JSON, no newlines>\r\n
<header: "key [unit]" RFC 4180 record>\r\n
<one row record per tick>\r\n
```

- The metadata section is every leading line beginning with `# `; it ends at the first line that
  does not. The two metadata lines are exactly `provenance` and `configuration`, each a single-line
  compact JSON value. No other metadata keys exist yet; the format is open to more later.
- The header is `CsvEncoding::header` output (`key [unit]`, bare `key` when the unit is empty) —
  identical to the prior `/export` CSV header.
- Each row is `CsvEncoding::record` output for the aligned values.

`open` writes the metadata section and header immediately and returns the session holding the
`BufWriter`. `finish` flushes and `sync_all`s. A session dropped without `finish` leaves a partial
file; the free `discard(path)` (added in ticket 05, not here) removes it on non-success.

## Files to change

- `crates/sls-server/src/result_writer.rs` — **new**.
- `crates/sls-server/src/result_writer/tests.rs` — **new** (the `mod tests;` sibling-file pattern
  used by `export.rs`).
- `crates/sls-server/src/lib.rs` — add `mod result_writer;` (alphabetical, after `mod project;` and
  before `mod record;`).

## Code to write

`crates/sls-server/src/result_writer.rs` (complete file):

```rust
//! The result-writing seam: one job result written to the server's filesystem.
//!
//! CSV is the only format today; the trait exists so other formats can plug in
//! without changing the evaluation (ADR 0002).

use crate::export::{Column, Csv, CsvEncoding};
use crate::Failure;
use serde_json::Value;
use std::io::{BufWriter, Write};
use std::path::Path;

/// One session writing one result one row at a time; the owned file closes on drop.
///
/// `#[allow(dead_code)]` is temporary: ticket 05 wires the writer into the
/// evaluation, which is the first production consumer (precedent: `MemoryTicks`
/// in ticket 02).
#[allow(dead_code)]
pub(crate) trait ResultSession {
    /// Append one flattened row as a single RFC 4180 record.
    fn row(&mut self, values: &[Value]) -> Result<(), Failure>;
    /// Flush buffered rows and synchronize them with the storage device.
    fn finish(&mut self) -> Result<(), Failure>;
}

/// Writes one job result to the server's filesystem, durably.
///
/// The seam behind which concrete formats live: the evaluation feeds the same
/// metadata, columns, and rows regardless of format, so a new format needs no
/// evaluation change.
#[allow(dead_code)]
pub(crate) trait ResultWriter {
    /// Open one result at `path`, writing the metadata section and unit-bearing header.
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure>;
}

/// The self-describing CSV result: metadata section, unit-bearing header, one row per tick.
#[allow(dead_code)]
pub(crate) struct CsvResultWriter;

impl CsvResultWriter {
    /// One `# key: <compact JSON>\r\n` metadata line.
    fn metadata_line(key: &str, value: &Value) -> Result<Vec<u8>, Failure> {
        let mut line = format!("# {key}: ").into_bytes();
        serde_json::to_writer(&mut line, value)?;
        line.extend_from_slice(b"\r\n");
        Ok(line)
    }
}

impl ResultWriter for CsvResultWriter {
    fn open(
        &self,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        columns: &[Column],
    ) -> Result<Box<dyn ResultSession>, Failure> {
        let file = std::fs::File::create(path)?;
        let mut output = BufWriter::new(file);
        output.write_all(&Self::metadata_line("provenance", provenance)?)?;
        output.write_all(&Self::metadata_line("configuration", configuration)?)?;
        let csv = Csv::new(columns.to_vec());
        output.write_all(&CsvEncoding::header(&csv))?;
        sync_parent(path)?;
        Ok(Box::new(CsvSession { output, csv }))
    }
}

struct CsvSession {
    output: BufWriter<std::fs::File>,
    csv: Csv,
}

impl ResultSession for CsvSession {
    fn row(&mut self, values: &[Value]) -> Result<(), Failure> {
        self.output.write_all(&CsvEncoding::record(&self.csv, values)?)?;
        Ok(())
    }

    fn finish(&mut self) -> Result<(), Failure> {
        self.output.flush()?;
        self.output.get_ref().sync_all()?;
        Ok(())
    }
}

/// Synchronize the owning directory so creation/removal of the result is durable.
fn sync_parent(path: &Path) -> Result<(), Failure> {
    std::fs::File::open(
        path.parent().ok_or("result destination needs a parent directory")?,
    )?
    .sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
```

Notes for the implementer:

- `CsvEncoding::header`/`record` are the `pub(crate)` trait methods; `Csv::header`/`record` are
  private to `export.rs`, so route through the trait exactly as above.
- The session owns its `Csv` (columns) and `BufWriter`; the table is never buffered — memory stays
  bounded regardless of tick count.
- `Box<dyn ResultSession>` keeps the session type behind the seam.
- `sync_parent` is a **local** helper (do not import `result_store`'s private one — that module goes
  away in ticket 05). It is used here by `open`, so it is not dead code.
- `#[allow(dead_code)]` on `ResultWriter`/`ResultSession`/`CsvResultWriter` (and remove any that
  Clippy does not flag). `CsvSession` is referenced by `open`'s body, so it may not need the
  attribute — add it only where Clippy complains. Ticket 05 removes all of these when the writer
  gains a production caller.

## Tests to write

`crates/sls-server/src/result_writer/tests.rs`, driving `CsvResultWriter` over a `tempfile` dir.
Follow Angry Tests: one declarative assertion per test; a fixture owns the observation. Add a small
fixture that runs a writer over given columns/rows and returns the decoded file text (split into
`metadata: Vec<String>`, `header: String`, `rows: Vec<String>`).

- `writes_the_metadata_section_first` — the file begins with exactly two `# `-prefixed lines; the
  first is `# provenance: <json>` and the second `# configuration: <json>`, each round-tripping
  through `serde_json::from_str` to the original value.
- `writes_a_unit_bearing_header` — the first non-`#` line equals `CsvEncoding::header` for the same
  columns: assert `gain_dbi [dBi]` appears for a unit-bearing column and `branch` (bare) for a
  unit-less string column.
- `writes_one_row_per_tick_in_order` — N `row(..)` calls yield N records after the header, in order,
  each matching `CsvEncoding::record` for those values.
- `appends_rows_incrementally_without_buffering_the_table` — assert the session holds only the
  columns (not the accumulated rows): after writing many rows the file has them, but the `CsvSession`
  has no `rows` field (compile-time property; assert the observable `finish` produces the full file).
- `rejects_a_row_whose_width_differs_from_the_columns` — `row(..)` with the wrong number of values
  returns an error (message contains "width"), and `finish` is never reached.
- `the_writer_contract_is_polymorphic` — a second trivial `ResultWriter` implementation (a test
  double that records its inputs) proves the trait is not CSV-specific and that `open` is the single
  seam the evaluation will call.

## Implementation order

1. Create `result_writer.rs` (production code above).
2. Create `result_writer/tests.rs` with the fixture + six tests.
3. Add `mod result_writer;` to `lib.rs`.
4. `mise run fmt`, then `cargo clippy -p sls-server --all-targets -- -D warnings` (the
   `#[allow(dead_code)]` markers must silence the test-only items), then
   `cargo test -p sls-server --lib`.
5. EO/Angry audit: single-assertion tests, fixture-owned observation, no imperative scripts.

## Acceptance criteria & definition of done

- [ ] A `ResultWriter` trait whose behavior is "write one result" exists, with `CsvResultWriter` as
      the only production implementation.
- [ ] The CSV is self-describing: metadata section (provenance + resolved configuration), then a
      unit-bearing header, then one row per tick, appended with bounded memory.
- [ ] Header and row bytes reuse the existing `Csv`/`CsvEncoding`, matching the prior `/export` CSV.
- [ ] The contract is extensible to other formats without touching the evaluation (proven by a test
      double).
- [ ] Unit tests cover the above; `mise run fmt` + full `mise run ci` green (with the temporary
      `#[allow(dead_code)]` accepted for this expand step).
