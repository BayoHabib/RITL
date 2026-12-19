# Research Milestone R2J validation record

Implemented scope:

- content-addressed `SchedulePartitionTransfer` transactions;
- exact consumption of an R2H partition-movement identity;
- one timed interval per physical partition-hop event;
- same-link serialization and cross-link store-and-forward overlap;
- fragment subjects distinct from whole materializations;
- source, relay, and destination residence episodes per fragment;
- dense episode/hop identity and interval validation;
- hop-source and consumer-local availability checks;
- one complete no-teleportation genealogy per fragment;
- whole-plus-fragment per-store capacity sweep;
- independent schedule identity in `StrategyPhysicalState`;
- typed `schedule-partition-transfer` CLI and strategy-pipeline support;
- canonical recursive pipeline audit.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer" --name r2j_tiled
```

Tiled fixture result:

```text
step kinds: tile-add -> transpose-layout -> place-layout
            -> partition-transfer -> schedule-partition-transfer
partitions:                       2
timed hops:                       4
fragment/whole replica episodes: 9
no-teleportation paths:           2
constructed makespan:             6 abstract units
store0 peak:                     96 / 128 bytes
relay0 peak:                     48 /  48 bytes
store1 peak:                     96 / 128 bytes
capacity feasible:               true
pipeline edges:                   4
closed scoped obligations:       41
open scoped obligations:         31
audit status:                    canonical-and-continuous
```

Each hop still has a structural one-unit duration. R2J does not claim
bandwidth, latency, device binding, backend execution, or measurements. R2K
will add optional service laws while preserving the distinction between exact
schedule structure, modeled duration, and empirical observation.
