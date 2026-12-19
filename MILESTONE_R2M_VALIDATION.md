# Research Milestone R2M validation record

Implemented scope:

- exact rational modeled residence boundaries;
- distinct whole-materialization and fragment subjects;
- source, relay, and destination episode construction per fragment;
- modeled whole-object and retained-output episodes;
- dense episode and positive-lifetime validation;
- full-interval hop-source availability checks;
- full-interval consumer-local fragment availability checks;
- retained-value observation-boundary checks;
- finite rational per-store event sweep;
- exact modeled peaks, peak times, and capacity feasibility;
- `PeakResidence` closure for assumed and calibrated service models;
- content-addressed candidate and resource records including residence facts.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer:ex_z:3:48:128;schedule-partition-transfer;model-calibrated-partition-service:fixture-r2m:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true:0,1,4,1,true" --name r2m_slow_relay
```

Slow-downstream fixture result:

```text
partitions:                       3 x 16 bytes
structural timed hops:            6
structural replica episodes:      12
modeled residence episodes:       12
link0 duration per fragment:      1
link1 duration per fragment:      4
structural makespan:              7 abstract units
modeled makespan:                 16
structural relay peak:            32 / 48 bytes
modeled store0 peak:              96 / 128 bytes at time 1
modeled relay peak:               48 /  48 bytes at times 4 and 5
modeled store2 peak:              96 / 128 bytes at time 15
modeled capacity feasible:        true
modeled peak residence:           closed
pipeline edges:                   5
closed scoped obligations:        50
open scoped obligations:          34
evidence source:                  calibration
audit status:                     canonical-and-continuous
```

R2M remains on the initial fixed two-link path. R2N subsequently generalized
physical paths and link-calibration arity; R2O then performed the R2 closure
audit before R3 search.
