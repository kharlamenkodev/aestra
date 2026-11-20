# Ingredient model stages are internal, validated by tests

Status: accepted

The engine exposed eight workload kinds — element, endpoints, array, angular sweep, UMa LOS path
loss, link budget, distance sweep, and timeline — as API admission targets, largely to validate each
ingredient against independent references. We now expose **only the timeline scenario** to users.
The ingredient stages (element, endpoints, array, propagation, budget) and their sweep/distance
evaluation modes stay as code, exercised by unit and reference tests, but are removed from the
public API; the budget remains the per-tick SNR computation the timeline runs.

## Consequences

- The public admission surface shrinks to scenario-by-id.
- Each ingredient's independent reference validation lives in tests only; the decomposition is kept
  because it is the 3GPP model and the basis for future SINR/Doppler work.
