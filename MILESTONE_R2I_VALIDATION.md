# Research Milestone R2I validation record

Implemented scope:

- content-addressed `ScheduleTransfer` transactions consuming an exact R2G
  movement identity;
- augmented producer/transfer/consumer precedence;
- deterministic precedence-feasible abstract-unit compute and transfer
  schedule;
- explicit compute placement in `store0` and `store1` with rejection of
  undeclared cross-store dependencies;
- dense initial, compute-origin, and copy-origin replica episodes;
- Chapter 2 local-read, transfer-source, observation, and no-teleportation
  validation;
- exact Chapter 2 per-store capacity sweep;
- independent schedule identity in `StrategyPhysicalState`;
- typed `schedule-transfer` strategy step and CLI syntax;
- audited
  `tiling -> layout -> placement -> transfer -> schedule-transfer`
  composition.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;transfer:ex_z:128:0;schedule-transfer" --name r2i_tiled
```

Tiled fixture result:

```text
step kinds: tile-add -> transpose-layout -> place-layout
            -> transfer-placement -> schedule-transfer
compute actions:                 4
transfer actions:                1
constructed makespan:            4 abstract units
replica episodes:                5
no-teleportation paths:          1
store0 scheduled peak:          48 / 128 bytes
store1 scheduled peak:          96 / 128 bytes
capacity feasible:              true
pipeline edges:                  4
closed scoped obligations:      41
open scoped obligations:        31
audit status:                   canonical-and-continuous
```

The schedule deliberately has no affine link model. Its unit transfer duration
is a structural scheduling convention, not a calibrated latency. Partitioned
multi-hop fragments, service rates, machine binding, backend code, and
measurements remain open for R2J and later milestones.
