# Research Milestone R2L validation record

Implemented scope:

- content-addressed `PartitionServiceCalibration` records;
- nonzero external evidence commitment and positive sample count;
- dense heterogeneous affine service law per scheduled link;
- explicit `EvidenceSource::Calibration` provenance;
- exact schedule and calibration consumption by transaction identity;
- recursive calibration, transaction, candidate, resource, step, and pipeline
  audits;
- topology compatibility checks between calibration and scheduled hierarchy;
- exact rational heterogeneous hop intervals and modeled makespan;
- calibrated service identity in `StrategyPhysicalState`;
- typed `model-calibrated-partition-service` CLI support;
- explicit open modeled peak-residence obligation under unequal link rates.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:2:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2l:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:1,2,24,1,true:1,4,12,1,true" --name r2l_tiled
```

Tiled fixture result:

```text
step kinds: tile-add -> transpose-layout -> place-layout
            -> partition-transfer -> schedule-partition-transfer
            -> model-partition-service
partitions:                       2
modeled hops:                     4
payload per fragment:            24 bytes
calibration samples:              32
calibration evidence commitment:  4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc
link0 startup/rate:                1/2, 24 bytes / 1 time unit
link0 duration:                    3/2
link1 startup/rate:                1/4, 12 bytes / 1 time unit
link1 duration:                    9/4
structural makespan:               6 abstract units
modeled makespan:                  9
exclusive links:                  true
modeled peak residence:           open
pipeline edges:                   5
closed scoped obligations:        49
open scoped obligations:          35
evidence source:                  calibration
raw measurements:                 external-by-commitment
audit status:                     canonical-and-continuous
```

R2L does not claim that the external evidence commitment has been interpreted
as raw measurements inside RITL, and it does not publish structural memory
peaks as calibrated peaks. R2M will perform the exact rational residence and
capacity sweep required by heterogeneous timing.
