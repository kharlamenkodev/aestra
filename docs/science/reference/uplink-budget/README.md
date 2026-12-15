# Independent uplink (UE-to-gNodeB) budgets

Frozen before the bidirectional timeline implementation: `independent.json`, five named cases,
70-digit arithmetic, `generate.py` executed with CPython 3.12 and mpmath 1.3.0. The generator imports
no project runtime and calls no Rust/API implementation. It composes the accepted analytic
rotation-matrix and separable Dirichlet array-factor oracle of
[`link-budget/generate.py`](../link-budget/generate.py) in the **UE-to-gNodeB** direction: the UE is
the 1x1 local-boresight transmitter and the gNodeB is the 4x4 geometric receive-steered receiver,
over the same Decimal UMa LOS path loss and exact SI noise arithmetic.

## Pinned radio assumptions and provenance

- **UE conducted transmit power: 23 dBm.** Fixed open-loop full-power UE transmission, matching
  3GPP TS 38.101-1 UE power class 3 (23 dBm nominal maximum output power); no uplink power control
  or feedback loop is modeled.
- **gNodeB receive noise figure: 5 dB.** Fixed receiver NF referenced to `T0 = 290 K`, so
  `Te = 290 * (10^(5/10) - 1)` K and `N = k * B * (Tsource + Te)` over the common 20 MHz
  rectangular passband (convention `matched-rectangular-channel-v1`).
- **Reciprocity check.** Against the 46 dBm / 7 dB downlink on the same reciprocal array geometry,
  the 23 dBm transmit power contributes `-23.00 dB` and the quieter 5 dB (versus 7 dB) gNodeB
  receiver lowers the noise floor by `2.00 dB` at 290 K (`10^(5/10) / 10^(7/10) = 10^(-0.2)`).
  The net SNR shift is therefore `-21.00 dB`: `SNR_UL = SNR_DL - 21.00 dB`.

## Reproduction and tolerances

Optional reproduction outside normal Rust tests (offline only; mpmath is never a runtime or CI
dependency):

```sh
/tmp/sls06-reference/bin/python docs/science/reference/uplink-budget/generate.py
```

Core tests consume only the committed decimal strings rounded to binary64. Absolute agreement on
received power (dBm), noise (dBm), SNR (dB), and gNodeB receive gain (dBi) is `1e-8` dB; relative
watt-power agreement is `1e-12`. The cases cover the nominal 35 m link, the 100 m and 200 m
endpoints of the committed `move-away` trajectory, an off-axis UE requiring geometric gNodeB
receive steering, and an off-boresight UE transmit orientation.
