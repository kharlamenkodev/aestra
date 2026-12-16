# Aestra

The shared vocabulary for the Aestra domain: the server owns fixed scenarios and runs them, a client
(the CLI) controls and monitors jobs, and results are CSV files on the server.

## Language

**Scenario**:
A server-owned, id-keyed simulation definition: one static configuration plus ordered tick frames,
authored as a TOML document.
_Avoid_: preset, template.

**Catalog**:
The server's fixed set of scenarios, exposed by id.

**Scenario preview**:
A bounded view of a Scenario's planned geometry and UE motion, published with its Catalog entry
for inspection before launching a Job.
_Avoid_: thumbnail, illustration, diagram.

**Project**:
A root directory marked by a `.aestra/` store, owning that project's jobs and results; selected by its
path.
_Avoid_: workspace, folder.

**Job**:
One admitted execution of a scenario within a project; at most one result per job.
_Avoid_: run, simulation (as the stored concept).

**Result**:
The CSV artifact of a completed job: a self-describing table that embeds the job's provenance and
resolved configuration, followed by one downlink and one uplink row per `(tick, ue_id)`. Read from
the server's filesystem, not over HTTP.

**Link direction**:
One half of a full-duplex timeline exchange: `downlink` (gNodeB PDSCH to the UE, 46 dBm / 7 dB NF)
or `uplink` (UE PUSCH to the gNodeB, 23 dBm / 5 dB NF), carried on each Result row as the
`direction` dimension.

**Bidirectional**:
A Scenario whose timeline evaluates both link directions — downlink and uplink — every tick, emitting
one Result row per `(tick, ue, direction)`. The single-UE/multi-UE timelines are bidirectional.
_Avoid_: duplex (the model does not simulate simultaneous transmit/receive, only one direction after the other).

**Provenance**:
The immutable scientific identity of a job: engine version, model revisions, coordinate/time
conventions, and 3GPP clause references, recorded for reproducibility.

**Workload kind**:
A class of computation the engine performs (element, endpoints, array, propagation, budget,
timeline). Only the timeline is user-facing; the ingredient stages are internal and validated by
tests.

**Plot spec**:
A saved, re-runnable recipe that names a Result and describes how to select, pair, and draw its
measurements, as a Vega-Lite JSON document. It references the Result by Job id and provenance rather
than embedding rows.
_Avoid_: chart config, dashboard.

**Field catalog**:
The enumerated measurements of a Result — each field's key, unit, and kind (dimension or measure) —
reconstructed from the Result's self-describing header.
_Avoid_: schema.

**Dimension**:
A textual field of a Result used to filter or group, such as `ue_id`, `direction`, or
`propagation_branch`; never plotted on a numeric axis.
_Avoid_: category, label.

**Measure**:
A numeric field of a Result plottable on an axis, such as `snr_db` or
`propagation_horizontal_distance_m`.
_Avoid_: metric.
