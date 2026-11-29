# PHY layer in the UE/gNodeB stack (PDSCH only)

Status: ready-for-agent

Design reached 2026-11-26 and recorded in the [PHY layer map](map.md); the BLER/SNR source
research lives in [research.md](research.md). This specification authorizes the described feature;
publishing it does not implement the feature.

## Problem Statement

A radio engineer can currently inspect only link-budget quantities — antenna gains, path loss,
received power, and SNR — for one gNodeB-to-UE downlink. There is no protocol stack, and no way to
ask whether a downlink data transmission is actually received. The engineer needs a PHY-layer model
on both endpoints that, for a downlink PDSCH transport block, decides reception through a
miss-detection rate derived from BLER-vs-SNR, so link quality can be connected to delivery.

The engineer also lacks a link-level simulator and does not know where to obtain BLER-vs-SNR tables
for PDSCH reception at the UE.

## Solution

Introduce a per-node protocol-stack abstraction whose bottom layer is a PDSCH-only PHY. The gNodeB
stack adds a traffic source layer above that PHY, which generates a constant-bitrate downlink load;
the gNodeB PHY transmits each transport block; the UE PHY receives it and decides delivery by a
miss-detection model: look up the transport-block BLER from a versioned AWGN BLER-vs-SNR curve keyed
by (physical channel, SNR, MCS, TBS), then draw a seeded pass/fail outcome. The curves are generated
offline with a pinned Sionna release (Apache-2.0) and imported as versioned curve data with recorded
provenance.
The existing deterministic link-budget SNR feeds the PHY, and no effective-SINR aggregation is
needed because the link is a deterministic single-path LOS with ideal channel knowledge and no
interference.

## User Stories

1. As a radio engineer, I want a protocol-stack abstraction on both the UE and the gNodeB, so that physical-layer behavior has a defined home rather than living inside the link budget.
2. As a radio engineer, I want the first layer of each stack to be a PHY layer, so that a stack can grow further protocol layers later without rework.
3. As a radio engineer, I want the PHY layer to support PDSCH only at first, so that the initial model has a bounded validation scope.
4. As a radio engineer, I want the gNodeB PHY to transmit a PDSCH transport block, so that the downlink data path is represented rather than assumed.
5. As a radio engineer, I want a traffic source layer above the gNodeB PHY, so that a downlink has a defined load to transmit rather than an implicit full buffer.
6. As a radio engineer, I want a constant-bitrate traffic model with a configurable bitrate, so that the first load is simple, deterministic, and reproducible.
7. As a radio engineer, I want delivered throughput (goodput) reported under a configured load, so that I can see how load and link quality combine.
8. As a verification engineer, I want test cases at several constant bitrates, so that delivered throughput is shown to scale with the per-block BLER of the link.
9. As a radio engineer, I want the UE PHY to receive the transport block and produce a delivery verdict, so that reception is modeled rather than assumed.
10. As a radio engineer, I want the delivery verdict driven by a miss-detection (BLER) decision, so that reception follows a physically grounded error model instead of a hard SNR cutoff.
11. As a radio engineer, I want the BLER lookup keyed by physical channel, SNR, MCS, and transport-block size, so that the error model depends on the channel, its modulation, its coding, and the block size.
12. As a radio engineer, I want PDSCH, PUSCH, PDCCH, and PUCCH to select different BLER curve families, so that data channels (LDPC) and control channels (polar) use their own coding and modulation performance.
13. As a radio engineer, I want each received message to carry its physical-channel identity, so that the receiving PHY knows which channel the message belongs to.
14. As a radio engineer, I want the receiving PHY to demultiplex an incoming message by its channel tag and route it to the matching channel handler, so that each channel uses its own error model without guessing from the payload or SNR.
15. As a radio engineer, I want one PHY layer per node — one for the gNodeB and one for each UE — so that each endpoint's reception is modeled independently.
16. As a radio engineer, I want each UE's PHY layer to use its own link-budget SNR and its own seeded draw, so that one UE's outcome cannot affect another UE's.
17. As a maintainer, I want every PHY layer in a job to share one immutable curve repository while keeping per-node PRNG streams, so that the error model stays consistent and reproducible without coupling the nodes.
18. As a maintainer, I want each node (gNB and UE) to be a Node object that encapsulates its own stack and PHY layer, so that a node owns its protocol machinery end to end.
19. As a maintainer, I want the timeline to loop over nodes and trigger each node's tick-simulation method, so that per-tick simulation is driven uniformly through node objects rather than reaching into the PHY.
20. As a radio engineer, I want the BLER to be treated as a probability that yields a stochastic pass/fail outcome, so that a rate is not misread as a threshold.
21. As a radio engineer, I want the pass/fail draw seeded and the seed recorded in provenance, so that identical inputs with the same seed reproduce identical outcomes.
22. As a radio engineer, I want the first supported MCS set to be TS 38.214 Table 1, so that the modulation scope (QPSK, 16-QAM, 64-QAM) matches the agreed initial range.
23. As a radio engineer, I want one spatial layer and ideal channel knowledge, so that the first PHY abstraction matches the deferred-PDSCH scope already documented.
24. As a radio engineer, I want a small fixed set of transport-block sizes, so that curves are generated at exact points without interpolating across block sizes.
25. As a radio engineer, I want the effective SNR to equal the existing link-budget SNR, so that no aggregation is invented for the deterministic single-path link.
26. As a radio engineer, I want the delivered outcome observable per tick, so that I can inspect reception along with the existing link-budget columns.
27. As a radio engineer, I want the expected goodput for the delivered transport block, so that I can see payload delivered under the stated assumptions.
28. As a verification engineer, I want the BLER curves to carry provenance (physical channel, generator version, MCS table, receiver and channel assumptions), so that a result can be traced to its error-model source.
29. As a verification engineer, I want the supported channel, SNR, MCS, and TBS ranges recorded, so that interpolation or extrapolation cannot silently invalidate a result.
30. As a verification engineer, I want out-of-range inputs rejected, so that apparently valid output cannot conceal an invalid curve lookup.
31. As a verification engineer, I want the BLER lookup validated against independent offline reference data, so that a shared production-formula mistake cannot pass through self-comparison.
32. As a verification engineer, I want the curve data generated offline by Sionna and consumed by Rust tests, so that Python is never a runtime or CI dependency.
33. As a maintainer, I want the stack and PHY in sls-core, so that numerical behavior remains usable without a server or terminal.
34. As a maintainer, I want the curve data supplied by the server and consumed through a typed core contract, so that the engine stays data-agnostic and transport-free.
35. As a maintainer, I want the curve data to be versioned and immutable, so that later regeneration does not make old results ambiguous.
36. As a maintainer, I want the channel-aware curve contract, the tag-based demultiplexing, the one-PHY-per-node mapping, the node tick loop, and the traffic source layer to stay fixed as channels, nodes, and traffic models are added, so that a future channel or traffic model adds a curve family, channel handler, or source rather than a new lookup, routing, or instance signature.
37. As a simulation user, I want the seeded draw to preserve reproducibility, so that a completed run can be replayed.
38. As a simulation user, I want the determinism guarantee explicitly narrowed to deterministic-given-a-seed, so that the semantic change is documented rather than hidden.
39. As a simulation user, I want the PHY inputs (channel, MCS, TBS) and the traffic load immutable per job, so that a scenario's physical configuration stays reproducible.
40. As a maintainer, I want no runtime waveform simulation, GPU, or Python requirement, so that the PHY layer stays a curve-lookup abstraction.
41. As a maintainer, I want license-compatible curve data only, so that the repository's dependency policy is not violated by the error model.

## Implementation Decisions

### Integration with the current codebase

The stack and its PDSCH-only PHY layer are added entirely inside `sls-core`, reusing the existing
link-budget SNR as the PHY input. The server supplies versioned curve data that an offline Sionna
generator produced; `sls-cli` and `sls-ui` are unchanged and continue to consume the public HTTP
API. The object diagram below shows how the new objects attach to what already exists.

The BLER lookup is channel-aware from the start. Each physical channel has its own
coding/modulation conditions — PDSCH and PUSCH use LDPC coding (TS 38.212), while PDCCH and PUCCH
use polar coding and low-order modulation — so their AWGN BLER families differ and must never be
shared. The curve contract therefore takes a `channel` selector:
`bler(channel, snr, mcs, tbs) → BLER`. The first milestone generates and implements only the PDSCH
family, but the selector is part of the contract so later channels add a curve family and a channel
implementation without changing the lookup signature.

Before a BLER lookup can run, the receiving PHY must decide which physical channel a message is on.
In a real NR receiver that demultiplexing reads the resource grid (which REs/symbols belong to which
channel). This system-level model has no waveform or resource grid, so the discriminator rides on the
message itself: the transmitter builds a `PhyMessage` tagged with its channel, and the receiver's
`PhyLayer.receive(message, snr)` demultiplexes on that tag, routing to the matching channel handler
(PDSCH today; PDCCH/PUCCH/PUSCH later). The channel handler then selects its own curve family and
runs its own seeded draw. A future scheduler/resource map can add a resource-position demux on top of
this without changing the tag-based dispatch, which stays the authoritative discriminator.

```mermaid
classDiagram
    direction TB

    namespace sls-core {
        class Node {
            <<interface>>
            +simulate_tick(frame, link)
        }
        class Stack {
            +node_id
        }
        class TrafficSource {
            +bitrate
            +generate(bitrate) PhyMessage
        }
        class LinkBudget {
            +snr_db() f64
        }
        class PhyMessage {
            +channel
            +mcs
            +tbs
            +payload
        }
        class PhyLayer {
            <<interface>>
            +receive(message, snr) Verdict
        }
        class PdschPhy {
            +transmit(tb) PhyMessage
            +receive(message, snr) Verdict
        }
        class BlerCurveRepository {
            +bler(channel, snr, mcs, tbs) f64
        }
        class Prng {
            +seed
            +next_uniform() f64
        }
    }

    namespace sls-server {
        class TimelineEvaluation {
            +evaluate_tick()
        }
        class CurveRepository {
            +load(version)
        }
    }

    namespace offline {
        class SionnaGenerator {
            +generate_bler_curves()
        }
    }

    Node o-- Stack : encapsulates
    Stack o-- TrafficSource : owns layer above PHY (gNB only)
    Stack o-- PhyLayer : owns first layer
    TrafficSource ..> PdschPhy : offers transport blocks
    PdschPhy ..> PhyMessage : transmits (channel = PDSCH)
    PhyMessage ..> PhyLayer : arrives (channel tag)
    LinkBudget --> PhyLayer : feeds SNR
    PhyLayer <|.. PdschPhy : implements
    PhyLayer ..> PdschPhy : demux on message.channel
    PdschPhy --> BlerCurveRepository : bler(channel = PDSCH, ...)
    PdschPhy --> Prng : seeded pass/fail draw
    CurveRepository --> BlerCurveRepository : supplies versioned data
    SionnaGenerator ..> CurveRepository : generates JSON/CSV
    TimelineEvaluation --> Node : loops per tick, calls simulate_tick()
```

When other physical channels are introduced, the seam does not move: the demultiplexer fans out by
`message.channel` to the matching handler, each handler calls the same `BlerCurveRepository` with its
own channel key, and the offline generator emits one more curve family into the same versioned data.
The demultiplexing decision is the channel tag on the message, never an inspection of the payload or
the SNR.

```mermaid
classDiagram
    direction TB

    namespace sls-core {
        class PhyMessage {
            +channel
            +mcs
            +tbs
            +payload
        }
        class PhyLayer {
            <<interface>>
            +receive(message, snr) Verdict
        }
        class PdschPhy
        class PuschPhy
        class PdcchPhy
        class PucchPhy
        class BlerCurveRepository {
            +bler(channel, snr, mcs, tbs) f64
        }
    }

    PhyMessage ..> PhyLayer : channel tag
    PhyLayer <|.. PdschPhy : implements
    PhyLayer <|.. PuschPhy : implements
    PhyLayer <|.. PdcchPhy : implements
    PhyLayer <|.. PucchPhy : implements
    PhyLayer ..> PdschPhy : demux on message.channel
    PhyLayer ..> PuschPhy : demux on message.channel
    PhyLayer ..> PdcchPhy : demux on message.channel
    PhyLayer ..> PucchPhy : demux on message.channel
    PdschPhy --> BlerCurveRepository : channel = PDSCH
    PuschPhy --> BlerCurveRepository : channel = PUSCH
    PdcchPhy --> BlerCurveRepository : channel = PDCCH
    PucchPhy --> BlerCurveRepository : channel = PUCCH
```

The five test seams map directly onto these diagrams: the `sls-core` node, stack, and PHY-layer
contract (`Node`/`Stack`/`PhyLayer`/`PdschPhy`), the channel-aware curve data type
(`BlerCurveRepository` + `CurveRepository`), the link-budget SNR feed (`LinkBudget → PhyLayer`), the
seeded PRNG (`Prng`), and the offline generator (`SionnaGenerator`).

### Node mapping: one PHY layer per node

The PHY layer is not a global singleton. It lives in `sls-core` as a per-node object: every node —
the single gNB and every UE — is a `Node` that encapsulates exactly one `Stack`. The stack's bottom
layer is a PDSCH-only PHY (a `PdschPhy` today); the gNB stack additionally owns a `TrafficSource`
layer above it. The gNB node's PHY is the transmit half; each UE node's PHY is a receive half bound
to that UE's own gNB-to-UE link.

The timeline drives the simulation by looping over nodes: each tick it calls every node's
`simulate_tick(frame, link)` method. A gNB node's tick runs the traffic source (generating the
constant-bitrate load as PDSCH messages) and the transmit half; a UE node's tick runs the receive
half (link-budget SNR → demux → BLER lookup → seeded draw → verdict). The node owns its stack, so the
timeline never reaches into the layers directly — it only triggers the per-node tick method.

For a scenario with one gNB and M UEs there are therefore M+1 nodes, M+1 stacks, and M+1 PHY layer
instances. The UE PHY layers are independent: each consumes its own link-budget SNR (the existing
per-link evaluation already computes one link per UE) and runs its own miss-detection draw. They
share one immutable `BlerCurveRepository` per job, and the seeded PRNG is per-node — each node
derives its own stream from the job seed plus the node identity, so verdicts are independent across
UEs while the whole run stays reproducible from the recorded seed. This preserves the multi-UE
contract (one gNB, one or more UEs, each link evaluated independently): adding or removing a UE adds
or removes that UE's own node, stack, and PHY instance and cannot change another UE's verdict.

```mermaid
graph TD
    Timeline[TimelineEvaluation: loops over nodes per tick]

    subgraph core["sls-core"]
        Repo[(BlerCurveRepository - shared, immutable)]

        subgraph gnb["gNodeB node"]
            gNode[Node: gnb]
            gStack[Stack]
            gTraffic[TrafficSource: CBR]
            gPhy[PdschPhy: transmit]
        end

        subgraph ue1["UE node ue_1"]
            n1[Node: ue_1]
            s1[Stack]
            p1[PdschPhy: receive]
        end

        subgraph ue2["UE node ue_2"]
            n2[Node: ue_2]
            s2[Stack]
            p2[PdschPhy: receive]
        end
    end

    Timeline -- "simulate_tick(frame, link)" --> gNode
    Timeline -- "simulate_tick(frame, link)" --> n1
    Timeline -- "simulate_tick(frame, link)" --> n2
    gNode --> gStack --> gTraffic --> gPhy
    n1 --> s1 --> p1
    n2 --> s2 --> p2
    gPhy -- "PDSCH message" --> p1
    gPhy -- "PDSCH message" --> p2
    p1 --> Repo
    p2 --> Repo
```

Each UE box is a distinct `Node` instance: `ue_1` and `ue_2` each encapsulate their own stack and
PHY layer, both look up the same shared repository, and each draws from its own per-node PRNG stream.
The timeline triggers each node through its `simulate_tick` method and never touches the PHY
directly.

### Stack and PHY responsibility

- Add a per-node protocol-stack abstraction and a PHY-layer contract in `sls-core`, independent of
  server, client, and transport concerns. Each node (gNB or UE) is a `Node` object that encapsulates
  its `Stack`; the stack's first concrete layer is the PDSCH-only PHY, and the gNB stack adds a
  `TrafficSource` layer above it. The timeline drives each node through a `simulate_tick(frame, link)`
  method rather than reaching into the layers directly.
- The PHY layer has a transmit half (gNodeB) and a receive half (UE). The miss-detection decision
  belongs to the UE receive half only; the gNodeB transmit half supplies the transport block.
- The PHY receive contract takes an incoming `PhyMessage` (channel, MCS, TBS, payload) plus the
  existing deterministic link-budget SNR and produces a delivery verdict. It demultiplexes on the
  message's channel tag to select the channel handler, then runs that channel's BLER lookup and its
  seeded draw. All of this completes before the verdict is represented; the core exposes no
  stored-result getter or serialization of its own.
- The BLER curve contract is channel-aware: `bler(channel, snr, mcs, tbs)` selects the curve family
  for the physical channel. PDSCH and PUSCH (LDPC data channels) and PDCCH/PUCCH (polar control
  channels) must not share a curve family. Only the PDSCH family is generated and implemented in this
  milestone; the selector exists now so later channels extend the model without a new lookup signature.
- The effective SNR equals the link-budget SNR. No EESM/MIESM or other effective-SINR aggregation is
  introduced, justified by the single-path, single-layer, no-interference model.

### Traffic source and constant-bitrate load

- The gNodeB stack adds one layer above the PHY: a `TrafficSource` that generates the downlink load.
  For the first milestone it is a **constant-bitrate (CBR)** source with a configurable bitrate in
  bits per second. Each tick it emits the transport blocks that carry that tick's bits at the
  configured TBS, and the gNodeB PHY transmits each block as a PDSCH message.
- The offered load is the configured bitrate; the measured **delivered goodput** is the delivered bits
  divided by elapsed time, so load and link quality combine observably. The traffic load (bitrate) is
  part of the job's resolved configuration and provenance and is immutable per job, like the PHY
  inputs.
- The source is rate-limited by the PHY: it cannot emit more bits per tick than the configured MCS/TBS
  can carry in one slot, so a configured bitrate above capacity saturates at capacity (full-buffer is
  this saturation limit, not a separate model). No queueing, buffering, burst, or self-similar traffic
  model is introduced; bits above capacity are simply not offered.
- Tests exercise several constant bitrates — below, near, and above the per-slot capacity — and check
  that the delivered goodput equals the offered load times the per-block delivery probability, and
  saturates at capacity times that probability above capacity.

### BLER curve source, generation, and provenance

- BLER-vs-SNR curves are generated offline with a pinned Sionna release (Apache-2.0, compatible with
  the repository license allowlist). 5G-LENA/ns-3 tables are GPLv2 and are excluded.
- The curves are AWGN reference curves keyed by (physical channel, MCS, transport-block size),
  following TS 38.214 Table 5.1.3.1-1 and TS 38.212 LDPC/segmentation for PDSCH. The generator records
  its version, the channel, the MCS table, the receiver/channel assumptions, the TBS set, and the SNR
  grid. Data channels (LDPC) and control channels (polar) are distinct families; the first generated
  family is PDSCH only.
- The curves are imported as versioned data under the existing offline reference convention; Python is
  used only at generation time, never in the Rust runtime or CI.
- The curve contract records supported ranges and rejects out-of-range lookups explicitly; no silent
  interpolation across block sizes or extrapolation beyond the generated SNR grid is allowed.

### Outcome model

- The miss-detection decision is a transport-block BLER lookup `(channel, SNR, MCS, TBS) → BLER`,
  followed by a stochastic draw: the block fails when a uniform `u` in `[0, 1)` from a seeded PRNG
  satisfies `u < BLER`.
- The seed is part of the job's resolved configuration and provenance, so a re-run with the same seed
  reproduces the same outcomes. The existing determinism guarantee is narrowed to
  deterministic-given-a-seed, and this narrowing is stated explicitly rather than silent.
- A fixed BLER threshold is not used: a rate is a probability, not a hard SNR cutoff.

### First scope

- MCS scope is TS 38.214 Table 1 (QPSK, 16-QAM, 64-QAM), one spatial layer, ideal channel knowledge.
  Table 2 (256-QAM) and Table 3 are deferred.
- The first traffic model is constant bitrate with a configurable load; full-buffer is its saturation
  limit, not a separate model.
- The TBS is drawn from a small fixed set agreed during implementation; curves are generated at
  exactly those sizes. Allocation/overhead accounting (DMRS, RE counts, RB-level allocation) is not
  modeled in this milestone.
- The MCS, TBS, and traffic bitrate are static per job; no adaptive MCS, scheduling, queueing, or
  feedback is introduced.

## Testing Decisions

### Approved seams

Testing uses the following seams, confirmed during design:

1. The `sls-core` stack and PHY-layer contract: the numerical engine boundary, exercised without
   HTTP or a terminal.
2. The versioned, immutable BLER-curve data type and loader with provenance, supplied by the server
   and consumed through the typed core contract.
3. The existing link-budget SNR feeding the PHY receive path.
4. The seeded PRNG at the PHY outcome boundary, with the seed recorded in provenance.
5. The offline Sionna generator producing versioned curve data under the existing offline reference
   convention.

### What makes a good test

- Test observable behavior through the public core contracts and the public HTTP API, not private
  structure, getters, or call sequences.
- Prefer independent numerical fixtures generated offline (Sionna and/or a high-precision reference
  route) to expected values produced by the same production equations.
- Apply EO and Angry Tests rules to tests and support objects: immutable composed fixtures,
  code-free constructors, behavioral traits, one assertion expression per Rust test, one contracted
  behavior per assertion, and independent temporary resources.
- Reuse existing tests that already establish a rule; extend them only for gaps this feature creates.

### Coverage

- Validate the BLER lookup against committed offline curve fixtures at representative
  (channel, SNR, MCS, TBS) points, including the accepted range boundaries and rejection just outside
  them, and that a lookup against a channel without a generated family is rejected.
- Validate the seeded draw: a fixed seed produces a reproducible sequence of verdicts, and the seed
  appears in provenance; different seeds may differ.
- Validate traffic under load: run the timeline at several constant bitrates (below, near, and above
  the per-slot MCS/TBS capacity) and verify that the number of transport blocks emitted per tick
  matches the configured bitrate, that the delivered goodput equals the offered load times the
  per-block delivery probability, and that it saturates at capacity times that probability above
  capacity.
- Verify the deterministic-given-a-seed guarantee at the public core boundary and through the HTTP
  API where the seed is part of the resolved configuration.
- Verify the curve provenance and version are recorded with every run that uses them, following the
  existing provenance fixtures.
- Add independent reference checks for the curve data itself (generator version, assumptions,
  tolerances), consistent with the existing `docs/science/reference` README convention.
- Keep Python out of the Rust runtime and CI: optional curve regeneration is isolated exactly as the
  existing Sionna reference generation is.

## Out of Scope

- Uplink, PUSCH, and any physical channel other than PDSCH.
- Resource-grid-based channel demultiplexing (mapping channels to RE/symbol positions); the first
  model demultiplexes on the message's channel tag, not on a resource allocation.
- Any protocol layer above the traffic source or PHY: MAC, RLC, PDCP, HARQ, scheduling, adaptive
  MCS, CSI estimation, and feedback. The constant-bitrate traffic source is the only layer above the
  gNodeB PHY in this milestone.
- Traffic models other than constant bitrate (bursty, packetized/VoIP, self-similar), queueing,
  buffering, and per-tick variable load.
- Multi-cell or inter-user interference and SINR modeling; stochastic fading, NLOS, shadowing,
  Doppler, and clustered multipath.
- Multiple spatial layers, cross-polarized operation, beam search, and rank > 1.
- Runtime waveform simulation, a required GPU, or a required Python numerical runtime.
- RB-level allocation and overhead accounting (DMRS/RE counts) beyond the agreed fixed-TBS
  simplification.
- A claim of 3GPP conformance or full TR 38.901/38.214 calibration.

## Further Notes

The PDSCH abstraction was already declared deferred in the initial specification; this specification
re-scopes it to a PDSCH-only PHY layer with a BLER-vs-SNR miss-detection model, and supersedes the
older deferred-PDSCH discussion notes where they conflict. The stack abstraction is introduced
without enlarging the scenario to multiple cells or interference; the existing single-cell,
one-link-at-a-time physics remain authoritative.

Primary references identified during planning:

- [TS 38.214 V19.2.0 §5.1.3.1](https://www.etsi.org/deliver/etsi_ts/138200_138299/138214/19.02.00_60/ts_138214v190200p.pdf) — PDSCH MCS tables.
- [TS 38.212 §5.2.2](https://www.etsi.org/deliver/etsi_ts/138200_138299/138212/19.04.00_60/ts_138212v190400p.pdf) — LDPC base graphs and code-block segmentation.
- [Sionna PHY abstraction](https://nvlabs.github.io/sionna/sys/tutorials/notebooks/PHY_Abstraction.html) and [Sionna license (Apache-2.0)](https://raw.githubusercontent.com/NVlabs/sionna/main/LICENSE) — the offline curve-generation source.
- [InterDigital, New Radio Physical Layer Abstraction (ICC 2020)](https://arxiv.org/abs/2001.10309) — the standard EESM + AWGN BLER LUT workflow.
- [5G-LENA NrEesmErrorModel](https://cttc-lena.gitlab.io/nr/html/classns3_1_1_nr_eesm_error_model.html) — canonical BLER-table shape; excluded by GPLv2.

The full citation set and the license reasoning are in [research.md](research.md); the decision
frontier is recorded in [map.md](map.md) and its child tickets.
