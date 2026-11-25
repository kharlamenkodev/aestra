# How do cellular simulators identify and pair measurements?

Ticket: `.scratch/result-analysis/issues/01-pair-measurements.md`
Type: research · Label: wayfinder:research

## Summary

Across the primary sources, "one recorded observation" is almost always **one transmission-time unit for one
(link, UE, cell) tuple** — a **TTI / subframe / slot** in event-driven simulators (ns-3, OMNeT++/Simu5G, OAI,
MATLAB 5G Toolbox), or a **snapshot / drop** in Monte-Carlo simulators (Vienna 5G SL). Four things let an analyst
re-associate an outcome with geometry or another measurement:

1. **A stable per-UE identifier** that survives across time (IMSI in ns-3; `ue_id` in SLS).
2. **A cell/scoped identifier** that is _not_ the UE identity (RNTI / Cell ID / nodeId / BWP id), used to tie the
   sample to the serving cell, beam, and link.
3. **An explicit direction** — either as a separate file/column or embedded in the trace/signal name (`Dl`/`Ul`).
   Direction is almost never a boolean column; it is a _dimension of the metric name or file_.
4. **A time axis** that is a _slot counter_ (frame/subframe/slot) _and/or_ simulation seconds, and a **geometry
   reference** (2D vs 3D position) that shares that same clock so quality and distance can be joined on
   `(identity, time)`.

SLS's current wide CSV already _pre-joins_ everything onto one row per `(tick, ue_id)` — the analyst's pairing
problem is solved at write time, which is the opposite of ns-3/OMNeT++ (which force the analyst to join across
files or signals). SLS's real gaps relative to competitors are: **no explicit direction dimension** (DL-only is
implicit), **no cell/beam identifier** (single gNB is implicit), and **flattened geometry** that must be
re-assembled to reason about distance.

---

## Method

Findings are drawn from first-party sources only: official documentation, doxygen of the simulator source, NED
module definitions, and simulator papers authored by the simulator teams. Where a simulator is closed/under
academic license (Vienna), the first-party feature list and the team's own journal paper are used.

---

## Per-simulator findings

### 1. ns-3 LTE / LENA

**Unit of one sample.** The LTE PHY model's time granularity is the **TTI = 1 ms subframe**:

> "we need one fading value per TTI, i.e., every 1 ms (as this is the granularity in time of the ns-3 LTE PHY model)."
> — <https://www.nsnam.org/docs/models/html/lte-design.html>

MAC KPIs are "a trace of the resource allocation reported by the scheduler upon the **start of every subframe**".
RLC/PDCP KPIs are _different_: they are **aggregated over a time interval** whose duration is the
`RadioBearerStatsCalculator::EpochDuration` attribute. So ns-3 mixes per-subframe _events_ (MAC, PHY) and
per-epoch _aggregates_ (RLC/PDCP). — <https://www.nsnam.org/docs/models/html/lte-user.html>

**Identifiers.** The MAC KPI column layout is explicit (downlink):

> 1. Simulation time in seconds … 2. Cell ID 3. **unique UE ID (IMSI)** 4. Frame number 5. Subframe number 6. **cell-specific UE ID (RNTI)** 7. MCS of TB 1 8. size of TB 1 9. MCS of TB 2 10. size of TB 2
>    — <https://www.nsnam.org/docs/models/html/lte-user.html>

So ns-3 carries **two** UE identifiers with distinct scopes: `IMSI` (globally unique) and `C-RNTI`
(cell-scoped, can change at handover), plus `Cell ID`, `Frame number`, `Subframe number`, and (in PHY/RLC/PDCP
traces) a `Logical Channel ID` and `componentCarrierId`. The `PhyTransmissionStatParameters` struct records
`imsi`, `rnti`, `cellId`, `mcs`, `ccId`, `rv`, `txMode`. —
<https://www.nsnam.org/docs/release/3.36/doxygen/lte-enb-phy_8cc_source.html>

**Direction.** Direction is **not a column**. It is encoded in the trace-source name and the output filename:
`DlPhyTransmission`/`UlPhyTransmission`, `DlScheduling`/`UlScheduling`, and separate `Dl…Stats`/`Ul…Stats` files
(see the `EnableDl…`/`EnableUl…` trace methods and `PhyStatsCalculator` attributes `DlRsrpSinrFilename`,
`UlSinrFilename`). — <https://www.nsnam.org/docs/models/html/lte-user.html> ;
<https://www.nsnam.org/docs/release/3.29/doxygen/classns3_1_1_phy_stats_calculator.html>

**Unit conventions.** Time is recorded _both_ as "simulation time in seconds" and as a `(frame, subframe)`
counter. Signal/quality units are recorded raw: RSRP in dBm, SINR "in linear units" (RSRP/SINR file), MCS as an
integer index, TB size in bytes. — <https://www.nsnam.org/docs/models/html/lte-user.html>

### 2. ns-3 NR module / 5G-LENA (CTTC)

**Unit of one sample.** The NR **slot** (14 OFDM symbols; numerology-dependent length — 1 ms for numerology 0).
The 5G-LENA feature page defines the TTI/slot mapping and states that UEs are scheduled per slot. —
<https://5g-lena.cttc.es/features/phy>

**Identifiers.** `RxPacketTraceParams` carries `m_frameNum`, `m_slotNum`, `m_subframeNum`, `m_symStart`,
`m_rnti`, `m_cellId`, `m_bwpId`, `m_mcs`, `m_sinr`, `m_tbSize`, `m_tbler`. Trace sinks pass `(cellId, rnti,
avgSinr, bwpId)` (e.g. `NrPhyRxTrace::DlDataSinrCallback`), and the MAC control-message trace writes a CSV
header `Time / Entity / Frame / SF / Slot / VarTTI / nodeId / RNTI / bwpId / MsgType`. —
<https://cttc-lena.gitlab.io/nr/html/structns3_1_1_rx_packet_trace_params.html> ;
<https://cttc-lena.gitlab.io/nr/html/classns3_1_1_nr_phy_rx_trace.html> ;
<https://cttc-lena.gitlab.io/nr/html/nr-mac-rx-trace_8cc_source.html>

**Direction.** Same convention as LTE: direction lives in the trace-source name — `DlScheduling` vs
`UlScheduling`, `UlSinrTrace`, `DlCtrlSinr`/`DlDataSinr` vs their UL counterparts. The full trace list separates
DL/UL sources. — <https://cttc-lena.gitlab.io/nr/html/_trace_source_list.html>

**Note.** 5G-LENA adds dimensions SLS lacks: `bwpId` (bandwidth part) and `cellId`, and a `SfnSf` (system frame
number + slot) time type. A "beam" is represented through antenna/sector configuration rather than a per-row
beam ID in these traces.

### 3. OMNeT++ / Simu5G (evolution of SimuLTE)

**Unit of one sample.** NR **slot = TTI**:

> "NR subframes are further divided into up to 14 slots, which are the NR TTIs. A numerology index defines the
> slot duration, and UEs are scheduled in slots."
> — <https://simu5g.org/users-guide/overview>

**Identifiers.** `MacNodeId` (a per-node MAC id, assigned at registration via `Binder::registerNode`), plus a
`MacCid` connection key = `(ueId, LCID)` used to key per-bearer bookkeeping. The OMNeT++ module path itself is the
node identity for statistics. — <https://simu5g.org/api/classsimu5g_1_1Binder.html> ;
<https://simu5g.org/api/classsimu5g_1_1UlBacklogRegistry.html>

**Direction.** Direction is an **explicit suffix on every signal/statistic name** — `macThroughputDl` /
`macThroughputUl`, `harqErrorRateDl` / `harqErrorRateUl`, `rlcDelayDl` / `rlcDelayUl` (plus a `D2D` variant for
sidelink). The NED `@statistic` declarations attach a **unit** (`Bps`, `s`, `Byte/s`) and a **record mode**
(`mean`, `vector`, `count`, `sum(packetBytes)`, `simu5g_rateavg`), so the unit and the aggregation are declared
next to the signal. — <https://simu5g.org/neddoc/types/simu5g.stack.mac.LteMacBase> ;
<https://simu5g.org/neddoc/types/simu5g.stack.d2d.rlc.RlcMuxD2D>

**Direction is a dimension of the name, never a value.** This is the cleanest explicit-direction convention in
the surveyed tools and maps directly onto SLS's need for a direction dimension when UL arrives.

### 4. Sionna (NVIDIA) — System Level (SYS)

**Unit of one sample.** The **slot**: the simulation `call` "loops over slots" and performs scheduling, SINR,
link adaptation, and PHY abstraction once per slot (`num_slots = 1000`; a slot = `num_ofdm_sym = 14` symbols ×
subcarriers). — <https://nvlabs.github.io/sionna/sys/tutorials/notebooks/SYS_Meets_RT.html> ;
<https://nvlabs.github.io/sionna/sys/tutorials/notebooks/End-to-End_Example.html>

**Identifiers.** Not named IDs — **array indices** over `[num_bs, num_ut]` (BS and UT indices) carried as tensor
dimensions (`[batch, symbols, subcarriers, users, streams]`). Topology is `BS`/`UT` locations. —
<https://nvlabs.github.io/sionna/sys/api/sionna.sys.is_scheduled_in_slot.html>

**Direction.** Explicit and **required**: `SystemLevelScenario(…, direction=…)` takes `"downlink"` / `"uplink"`,
and link adaptation / power control are split by direction. — <https://nvlabs.github.io/sionna/phy/api/channel/wireless/sionna.phy.channel.tr38901.SystemLevelScenario.html>

**Missing-value convention.** Sionna's end-to-end example **masks unscheduled users with NaN** in the per-slot
history (`hist[...] = np.where(hist['harq'] == -1, np.nan, …)`) before averaging — an explicit convention for
"this user was not observed this slot", which SLS currently has no way to express. —
<https://nvlabs.github.io/sionna/sys/tutorials/notebooks/End-to-End_Example.html>

### 5. MATLAB 5G Toolbox (Wireless Network Toolbox)

**Unit of one sample.** The **slot**: `nrScheduler` "for each scheduled slot" prioritizes retransmissions then
schedules new transmissions, with separate `scheduleNewTransmissionsDL` / `scheduleNewTransmissionsUL` entry
points. — <https://www.mathworks.com/help/5g/ug/nr-plug-custom-scheduler-in-system-level-simulation.html>

**Identifiers.** NR radio identity (RNTI, cell identity) plus node objects (`nrGNB`, `nrUE`); statistics are
gathered at **APP / RLC / MAC / PHY** layers. Direction is explicit (`PDSCH` vs `PUSCH`,
`LinkAdaptationConfigDL` vs `…UL`, `configureScheduler` DL/UL arguments). —
<https://www.mathworks.com/help/5g/ug/overview-system-level-simulation-in-5g-network-analysis.html> ;
<https://www.mathworks.com/help/5g/system-level-simulation.html>

### 6. Vienna 5G System Level Simulator

**Unit of one sample.** **Monte-Carlo** evaluation ("average performance of large scale networks by means of
Monte Carlo simulations") with a **time-slot (TS / TTI)** inner loop; the team's paper describes the inner loop
running "once per TS (for FDD) or only in alternating TSs for TDD". —
<https://www.tuwien.at/etit/tc/wp-content/uploads/2023/11/listoffeatures-v1-4.pdf> ;
<https://link.springer.com/article/10.1186/s13638-018-1238-7>

**Identifiers / pairing.** Base stations and users are first-class typed objects; the _results_ themselves are the
pairing mechanism — outputs include "**link properties: LOS/NLOS, path loss, scheduling, cell association**",
i.e. a per-link/per-cell association ties each UE to its serving BS. — (list of features, above).

**Direction.** Notably close to SLS: "**Downlink transmission and uplink lite SINR**" — full data simulation is
downlink; uplink is reduced to a lite SINR. The earlier Vienna LTE-A system-level simulator is explicitly a
"**downlink** system level simulator". So a DL-only SLS with an anticipated UL is a known, named simplification
in the space. — <https://link.springer.com/article/10.1186/s13638-018-1239-6> (Vienna 5G LL paper, §history).

### 7. OpenAirInterface (OAI)

**Unit of one sample.** A **real-time event** (slot/TTI tick), not a batch row. OAI is a runnable RAN stack whose
T-tracer records per-event traces: the event DB (`T_messages.txt`) defines events such as
`T_ENB_PHY_UL_TICK(enb_id, frame, subframe)`; the GUI exposes "**Timeline views for DL/UL ticks, DCI, ACK/NACK**"
and "**Per-UE plots** (…MCS, throughput)". — <https://github.com/OPENAIRINTERFACE/openairinterface5g/blob/develop/common/utils/LOG/DOC/log.md>

**Identifiers / direction.** Events are tagged with `enb_id`, `frame`, `subframe`, and `RNTI`; the tracer
maintains an internal **RNTI ↔ ue_id mapping** to filter the protocol log by UE. Direction is embedded in the
event name (`_UL_` vs `_DLSCH_`/`PDSCH`). — <https://github.com/openairinterface/openairinterface5g/blob/develop/doc/data_recording.md>

OAI is the extreme of the event-driven model: every observation is a timestamped event that an analyst (or the
GUI) must re-assemble into a per-UE series by RNTI/frame/subframe.

---

## Event-driven example in depth: ns-3 trace sources → per-UE curve

ns-3 is the canonical _event-driven_ system-level simulator: nothing is pre-aggregated into a per-UE table; each
trace source fires once per transmission-time unit, and the analyst reassembles.

**Step 1 — collect events.** Enable traces; each `LteEnbMac/DlScheduling` event is a row
`(simulation-time-seconds, cellId, imsi, frameNo, subframeNo, rnti, mcsTb1, sizeTb1, …)`; each
`LteEnbPhy/DlPhyTransmission` event is a `PhyTransmissionStatParameters` carrying `(imsi, rnti, cellId, mcs,
ccId, rv, txMode)`; the DL RSRP/SINR trace yields `(time, cellId, imsi, rsrp_dBm, sinr_linear)`.
— <https://www.nsnam.org/docs/models/html/lte-user.html> ;
<https://www.nsnam.org/docs/release/3.36/doxygen/lte-enb-phy_8cc_source.html>

**Step 2 — key by stable identity.** The analyst keys on **IMSI** (globally unique), _not_ RNTI, because RNTI is
cell-scoped and reassigned at handover. ns-3's own stats helpers do exactly this: `LteStatsCalculator::FindImsiForEnb`
walks `DlPhyTransmission/…/UeMap/<RNTI>` to recover the IMSI from a path. —
<https://www.nsnam.org/docs/release/3.36/doxygen/lte-stats-calculator_8cc_source.html>

**Step 3 — sort → time series.** Sort by `(imsi, time)` to get a per-UE MCS/throughput/SINR series. The subframe
counter and the seconds column are redundant clocks; either orders the events.

**Step 4 — join geometry at a different cadence.** Position is _not_ in the same trace. Geometry lives in
`MobilityModel` (a `Vector3D` in meters); the analyst samples `GetPosition()` at the same simulation times (or
subscribes to the mobility `CourseChange` trace), computes distance with `GetDistanceFrom` (3-D Euclidean,
`CalculateDistance` on `Vector3D`), then **joins on `(imsi, time)`**. Because the scheduler event and the position
query share one simulated clock, the timestamp is the join key; where position changes continuously but quality is
sampled per-TTI, the analyst resamples or snaps position to the subframe boundary. —
<https://www.nsnam.org/docs/release/3.49/doxygen/db/ddb/classns3_1_1_mobility_model.html>

**Step 5 — account for interval vs instant.** If the analyst wants RLC/PDCP throughput, those KPIs are already
per-epoch aggregates with an explicit `(start time, end time)` window, so the join to a _point_ geometry is a
window↔point match, not a point↔point match — a subtlety SLS will hit when MCS/throughput become windowed metrics.

Net: the reassembly contract is **"join on (stable-UE-id, time); treat direction and cell as dimensions of the
source, not values"**.

---

## What "distance" means

- **ns-3.** Positions are `Vector3D` `(x, y, z)` in meters; `MobilityModel::GetDistanceFrom` returns 3-D Euclidean
  distance (`CalculateDistance` = √(Δx²+Δy²+Δz²)), and a 2-D overload exists for `Vector2D`. The 3GPP path-loss
  models in the same codebase separately use a **2-D horizontal** distance and a **3-D** distance. —
  <https://www.nsnam.org/docs/release/3.45/doxygen/de/dd1/vector_8cc_source.html> ;
  <https://www.nsnam.org/docs/models/html/mobility.html>
- **Vienna 5G SL.** "Placement of network elements is **3D in general**"; distance feeds the LOS/NLOS path-loss
  selection, and results carry "link properties: LOS/NLOS, path loss, … cell association". —
  <https://www.tuwien.at/etit/tc/wp-content/uploads/2023/11/listoffeatures-v1-4.pdf>
- **Sionna.** Topology is 3-D `BS`/`UT` locations; path loss (and its `get_pathloss` utility) is the geometry-
  derived quantity paired with per-slot SINR/MCS.
- **Reference points.** Universally, "distance" is **node-to-node** (BS/antenna position ↔ UE position); the only
  variance is whether the antenna phase center vs the node origin is used, and whether the metric is 2-D
  horizontal or 3-D Euclidean. SLS already records _both_ `propagation_horizontal_distance_m` (2-D) and
  `propagation_spatial_distance_m` (3-D), which is the same 2-D/3-D split 3GPP path-loss models make.

**Pairing geometry with a different cadence.** Geometry changes continuously (mobility) while quality is sampled
per slot/TTI. Every tool solves this by _sharing one clock_ and joining on `(identity, time)` — ns-3 joins by
simulation seconds, Sionna by the same slot tensor index, Vienna by the same TS iteration. No tool records
geometry _inside_ the quality sample; they either record it in a parallel trace (ns-3) or an aligned tensor
(Sionna) and join later.

---

## Limits of transferring these techniques to SLS's wide CSV

SLS's CSV is the _mirror image_ of ns-3/OMNeT++: instead of sparse per-event traces that force an analyst to
join, SLS **pre-joins** every measurement onto one row per `(tick, ue_id)`. The pairing problem is therefore
already solved at write time for same-row values. The gaps are the dimensions SLS does **not** carry:

1. **No direction column.** Every competitor makes DL/UL explicit — via separate files/columns (ns-3), a
   name suffix (Simu5G), or a required constructor parameter (Sionna). SLS is DL-only, so direction is a
   _scenario-level constant_ recorded only in provenance, not per row. A consumer cannot tell from a row that
   `snr_db` is downlink; and when UL arrives, there is no place to put it without a schema change. Vienna 5G SL
   shows the same DL-only/UL-lite simplification is survivable, but it names it ("downlink … uplink lite SINR").

2. **No cell/beam identifier.** ns-3/5G-LENA/Simu5G all carry a serving-cell id (`cellId`, `nodeId`) and, in NR, a
   `bwpId`, distinct from the UE identity. SLS has a single gNB, so there is no cell id and no serving-beam id;
   `ue_id` is the _only_ identity. The antenna/orientation columns are per-entity _static_ attributes, not a
   per-sample beam/link identifier, so a future beamformed or multi-cell run has no join key for "which beam
   produced this SNR".

3. **`ue_id` scope is under-specified.** ns-3 distinguishes `IMSI` (globally unique) from `RNTI` (cell-scoped).
   SLS's `ue_id` is the IMSI analog, but nothing documents that it is unique and stable across the whole job
   (not, say, a per-tick index). Text type is fine, but uniqueness/stability must be stated for it to be a join
   key.

4. **Flattened geometry.** Competitors keep a single position object/vector; SLS flattens to
   `gnb_position_m_x/y/z` and `ue_position_m_x/y/z`. This is composable (axis columns can be recombined), but it
   means "distance" is not a first-class field an analyst can select directly — SLS compensates by precomputing
   `propagation_horizontal_distance_m` (2-D) and `propagation_spatial_distance_m` (3-D). That convenience
   couples a _derived_ quantity (distance) into the _propagation_ columns; it can drift from the axis columns
   unless the schema asserts the invariant `spatial_distance = ‖gnb_pos − ue_pos‖`.

5. **Snapshot vs window is unstated.** SLS rows are per-tick snapshots (like ns-3 MAC/PHY per-subframe events),
   _not_ interval aggregates (unlike ns-3 RLC/PDCP KPIs, which carry an explicit `(start, end)` window). When
   MCS/throughput arrive, SLS must decide whether they are per-tick or per-window and record the window
   explicitly — otherwise a windowed value will be mistaken for an instant value, exactly the ns-3 pitfall.

6. **No "not observed" convention.** Sionna masks unscheduled users with NaN per slot. If SLS later records
   per-UE metrics that are absent in some ticks (no scheduling), it needs an explicit missing-value convention;
   today every row is a real observation, so the question never arises.

7. **Unit-bearing headers are a strength to preserve.** Competitors scatter units across prose docs
   (ns-3: "SINR in linear units", "RSRP in dBm") or NED `@statistic` blocks (Simu5G). SLS's `key [unit]` headers
   are strictly better and should remain the convention for any new column.

---

## Sources (primary)

- ns-3 LTE design: <https://www.nsnam.org/docs/models/html/lte-design.html>
- ns-3 LTE user (Simulation Output): <https://www.nsnam.org/docs/models/html/lte-user.html>
- ns-3 LTE `lte-common.h` / `lte-enb-phy` (PhyTransmissionStatParameters): <https://www.nsnam.org/docs/release/3.36/doxygen/lte-enb-phy_8cc_source.html>
- ns-3 LTE `lte-ue-phy.h` (ReportUeMeasurements: RNTI/cellId/RSRP/RSRQ): <https://www.nsnam.org/docs/release/3.45/doxygen/d6/d4c/lte-ue-phy_8h_source.html>
- ns-3 LTE `lte-stats-calculator.cc` (IMSI-from-path lookup): <https://www.nsnam.org/docs/release/3.36/doxygen/lte-stats-calculator_8cc_source.html>
- ns-3 `PhyStatsCalculator`: <https://www.nsnam.org/docs/release/3.29/doxygen/classns3_1_1_phy_stats_calculator.html>
- ns-3 `MobilityModel::GetDistanceFrom`: <https://www.nsnam.org/docs/release/3.49/doxygen/db/ddb/classns3_1_1_mobility_model.html>
- ns-3 `vector.cc` (CalculateDistance 2D/3D): <https://www.nsnam.org/docs/release/3.45/doxygen/de/dd1/vector_8cc_source.html>
- 5G-LENA PHY features (slot/numerology/TTI): <https://5g-lena.cttc.es/features/phy>
- 5G-LENA trace-source list: <https://cttc-lena.gitlab.io/nr/html/_trace_source_list.html>
- 5G-LENA `RxPacketTraceParams`: <https://cttc-lena.gitlab.io/nr/html/structns3_1_1_rx_packet_trace_params.html>
- 5G-LENA `NrPhyRxTrace`: <https://cttc-lena.gitlab.io/nr/html/classns3_1_1_nr_phy_rx_trace.html>
- 5G-LENA `nr-mac-rx-trace.cc` (event-log header): <https://cttc-lena.gitlab.io/nr/html/nr-mac-rx-trace_8cc_source.html>
- Simu5G overview (slot/TTI/numerology): <https://simu5g.org/users-guide/overview>
- Simu5G `LteMacBase` NED (signals/statistics/units): <https://simu5g.org/neddoc/types/simu5g.stack.mac.LteMacBase>
- Simu5G `Binder` (MacNodeId): <https://simu5g.org/api/classsimu5g_1_1Binder.html>
- Sionna SYS index: <https://nvlabs.github.io/sionna/sys/index.html>
- Sionna `SystemLevelScenario` (direction): <https://nvlabs.github.io/sionna/phy/api/channel/wireless/sionna.phy.channel.tr38901.SystemLevelScenario.html>
- Sionna SYS×RT / end-to-end notebooks (slot loop, NaN masking): <https://nvlabs.github.io/sionna/sys/tutorials/notebooks/End-to-End_Example.html>
- MATLAB 5G SLS overview: <https://www.mathworks.com/help/5g/ug/overview-system-level-simulation-in-5g-network-analysis.html>
- MATLAB `nrScheduler` (per-slot DL/UL): <https://www.mathworks.com/help/5g/ug/nr-plug-custom-scheduler-in-system-level-simulation.html>
- Vienna 5G SL feature list v1.4: <https://www.tuwien.at/etit/tc/wp-content/uploads/2023/11/listoffeatures-v1-4.pdf>
- Vienna 5G SL paper: <https://link.springer.com/article/10.1186/s13638-018-1238-7>
- Vienna 5G LL paper (DL-only heritage): <https://link.springer.com/article/10.1186/s13638-018-1239-6>
- OAI T-tracer docs: <https://github.com/OPENAIRINTERFACE/openairinterface5g/blob/develop/common/utils/LOG/DOC/log.md> ;
  <https://github.com/openairinterface/openairinterface5g/blob/develop/doc/data_recording.md>
