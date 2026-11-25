# How do cellular simulators identify and pair measurements?

Type: research
Label: wayfinder:research
Status: resolved
Assignee: DeepSeek (cellular research)

## Question

Using primary sources for cellular simulators, what does one recorded observation represent? Which identifiers, units, timing and direction let an analyst associate an outcome with geometry or another measurement? Investigate at least one event-driven example and the limits of transferring these techniques to current SLS CSVs.

## Answer

One recorded observation is almost always **one transmission-time unit for one (link, UE, cell) tuple** — a TTI/subframe/slot in event-driven simulators (ns-3, OMNeT++/Simu5G, OAI, MATLAB 5G Toolbox) or a snapshot/drop in Monte-Carlo simulators (Vienna 5G SL). An analyst re-associates an outcome with geometry or another measurement through four things: (1) a **stable per-UE identifier** (ns-3 IMSI vs cell-scoped RNTI; SLS `ue_id`); (2) a **cell/scoped identifier** distinct from the UE id (RNTI / Cell ID / nodeId / BWP id); (3) an **explicit direction**, expressed as a dimension of the metric name or file (`Dl`/`Ul`), never a boolean column; and (4) a **shared time axis plus a geometry reference**, joined on `(identity, time)` because quality is sampled per slot while position changes continuously.

SLS's wide CSV is the mirror image: it pre-joins everything onto one row per `(tick, ue_id)`, so same-row pairing is solved at write time. Its gaps versus competitors are: no explicit direction (DL is implicit), no cell/beam identifier, under-specified `ue_id` uniqueness/stability, flattened geometry (mitigated by precomputed 2-D/3-D distance columns), unstated snapshot-vs-window semantics, and no missing-value convention (Sionna uses NaN for unscheduled users).

Full cited findings: [research/01-pair-measurements.md](research/01-pair-measurements.md)
