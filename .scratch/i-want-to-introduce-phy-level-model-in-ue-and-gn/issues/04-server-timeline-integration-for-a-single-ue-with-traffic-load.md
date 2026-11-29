# 04: Server timeline integration for a single UE with traffic load

**Blocked by:** 02 · Core PHY model: node, stack, PDSCH PHY, channel-aware lookup, seeded verdict; 03 · CBR traffic source layer above the gNodeB PHY

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-server/src/workload/timeline.rs` — `TimelineWorkload::table`, `TimelineReport`
>   (`BudgetReport::observation(... snr_db)`), `TimelineLayout`/`TimelineField` (columns), and
>   `resolved()`/`provenance()` (where configuration/provenance are frozen).
> - `crates/sls-server/src/result_writer.rs` — `Column::number`/`string`, `Reading`
>   (`Reading::new(&row[key], key).number()`), `ResultWriter`/`ResultSession`.
> - `crates/sls-core/src/phy.rs` + `phy/traffic.rs` — the `Node`/`PhyLayer`/`TrafficSource` from tickets 02–03.
> - `crates/sls-server/src/run_record.rs` — provenance persistence/checking.

## Goal & non-goals

**Goal.** For a single-UE job, the server loads the versioned curves, resolves
`channel`/`mcs`/`tbs`/`seed`/`bitrate` into the resolved configuration and provenance, evaluates each
tick by driving the gNB node's `simulate_tick` (traffic source → transmit) and the UE node's
receive half, and emits per-tick PHY + traffic columns (`delivered`, `errored`, `bler`,
`offered_bits`, `goodput_bits`) in the CSV result — observable through the HTTP API and the real
executable, no Python at runtime.

**Non-goals.** No multi-UE per-node handling (ticket 05). No core PHY/traffic change. No
result-format change beyond new columns. No endpoint/route change.

## Architecture

The server already computes the per-tick, per-UE link-budget `snr_db` in `TimelineReport::observation`.
This ticket constructs one `BlerCurveRepository` and the gNB + UE nodes once (seeded from the resolved
seed), drives the gNB `simulate_tick` to emit PDSCH messages via the CBR source, runs the UE receive
half per message, and writes the summed verdict + offered/delivered bits into the row.
`TimelineLayout` gains the PHY/traffic fields, so the result writer emits them without a separate path.

The resolved configuration gains `phy: { channel, mcs, tbs, seed, bitrate_bps }`; provenance gains
the curve version. All are immutable per job.

## Files to change

- `crates/sls-server/src/workload/timeline.rs` — **modified** (resolve PHY+traffic config, drive nodes, add columns).
- `crates/sls-server/src/scenario.rs` — **modified** (admit + resolve `channel`/`mcs`/`tbs`/`seed`/`bitrate_bps`).
- `crates/sls-server/src/run_record.rs` — **modified** (record PHY/traffic config + seed + curve version).
- `crates/sls-server/src/result_writer.rs` — **unchanged** (reuse `Column`/`Reading`).

## Code to write

`TimelineLayout` gains the PHY/traffic fields (appended after the budget columns):

```rust
TimelineField::number("phy_delivered", "1",
    Box::new(|row| Reading::new(&row["phy_delivered"], "phy_delivered").number())),
TimelineField::number("phy_errored", "1",
    Box::new(|row| Reading::new(&row["phy_errored"], "phy_errored").number())),
TimelineField::number("phy_bler", "1",
    Box::new(|row| Reading::new(&row["phy_bler"], "phy_bler").number())),
TimelineField::number("phy_offered_bits", "bit",
    Box::new(|row| Reading::new(&row["phy_offered_bits"], "phy_offered_bits").number())),
TimelineField::number("phy_goodput_bits", "bit",
    Box::new(|row| Reading::new(&row["phy_goodput_bits"], "phy_goodput_bits").number())),
```

In `TimelineReport::observation`, after the budget row is built, drive the gNB source and the UE
receive half, then sum the verdict into the row:

```rust
let blocks = gnb.simulate_tick(frame, link)?;          // CBR source → PDSCH messages
let mut delivered = 0u64; let mut errored = 0u64; let mut goodput = 0u64; let mut bler_sum = 0.0;
for block in blocks {
    match ue.receive(&block, snr_db)? {
        Verdict::Delivered { bler, goodput: g } => { delivered += 1; goodput += g; bler_sum += bler; }
        Verdict::Errored { bler } => { errored += 1; bler_sum += bler; }
    }
}
let total = delivered + errored;
row["phy_delivered"] = json!(delivered);
row["phy_errored"] = json!(errored);
row["phy_bler"] = json!(if total > 0 { bler_sum / total as f64 } else { 0.0 });
row["phy_offered_bits"] = json!(offered_bits);
row["phy_goodput_bits"] = json!(goodput);
```

Notes for the implementer:

- Build the `BlerCurveRepository`, `CbrTrafficSource`, and nodes once before the tick loop, not per row.
- Resolve and validate `mcs`/`tbs`/`seed`/`bitrate_bps` at admission; record them in provenance.
- The gNB's `simulate_tick` drives the source and transmit half; the UE's receive half is called per
  emitted block.

## Tests to write

- `single_ue_result_carries_phy_and_traffic_columns` — the CSV header + rows include the PHY/traffic columns.
- `goodput_scales_with_bler` — across several bitrates, delivered goodput ≈ offered load × (1 − BLER).
- `above_capacity_saturates` — a bitrate above per-slot capacity yields offered bits = capacity.
- `verdict_is_seeded_and_reproducible` — re-running reproduces the columns; seed + curve version in provenance.
- `admission_rejects_unknown_phy_scope` — out-of-scope MCS/TBS/bitrate fails at admission.
- `executable_runs_without_python` — the real `sls` run completes with no Python invoked.

## Implementation order

1. Add `phy`/`traffic` fields to resolved config + provenance (`scenario.rs`, `run_record.rs`).
2. Build repository + source + nodes in `TimelineWorkload::table`.
3. Drive the nodes in `TimelineReport::observation` and add the columns.
4. Add the PHY/traffic columns to `TimelineLayout`.
5. `mise run fmt`, `cargo clippy -p sls-server --all-targets -- -D warnings`, `cargo test -p sls-server --lib`, then HTTP/process smoke tests.
6. EO/Angry audit.

## Acceptance criteria & definition of done

- [ ] Per-tick CSV rows carry delivered/errored/BLER plus offered and goodput bits for a single UE.
- [ ] The resolved config + provenance record `channel`/`mcs`/`tbs`/`seed`/`bitrate_bps` and the curve version.
- [ ] Goodput scales with BLER; load above capacity saturates.
- [ ] The PHY consumes the link-budget SNR; no effective-SINR aggregation.
- [ ] Full run completes through the executable with no Python; `mise run ci` green (EO/Angry Tests reviewed).
