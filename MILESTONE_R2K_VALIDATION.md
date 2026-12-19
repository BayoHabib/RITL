# Research Milestone R2K validation record

Implemented scope:

- content-addressed `ModelPartitionService` transactions;
- exact consumption of an R2J partition-schedule identity;
- checked affine startup-plus-payload service law;
- exact rational modeled start, completion, and duration per fragment hop;
- optional exclusive-link non-overlap validation;
- preserved store-and-forward causality and fragment order;
- consumer gating on completion of all destination fragments;
- exact rational modeled makespan;
- explicit `assumption` evidence and `modeled-not-measured` status;
- separate service identity in `StrategyPhysicalState`;
- typed `model-partition-service` CLI and strategy-pipeline support;
- canonical recursive pipeline audit.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-partition-service:1:2:24:1:true" --name r2k_tiled
```

Tiled fixture result:

```text
step kinds: tile-add -> transpose-layout -> place-layout
            -> partition-transfer -> schedule-partition-transfer
            -> model-partition-service
partitions:                       2
modeled hops:                     4
payload per fragment:            24 bytes
startup:                          1/2
payload rate:                     24 bytes / 1 time unit
duration per hop:                 3/2
structural makespan:              6 abstract units
modeled makespan:                 15/2
exclusive links:                 true
store0 peak:                     96 / 128 bytes
relay0 peak:                     48 /  48 bytes
store1 peak:                     96 / 128 bytes
capacity feasible:               true
pipeline edges:                   5
closed scoped obligations:       50
open scoped obligations:         34
evidence source:                 assumption
resource status:                 modeled-not-measured
audit status:                    canonical-and-continuous
```

R2K does not claim measured bandwidth, calibrated latency, device binding, or
backend execution. R2L will separate heterogeneous per-link laws from the
identified empirical evidence used to calibrate them.
