# Research Milestone R2N validation record

Implemented scope:

- content-addressed arbitrary finite partition paths;
- exact placement/path identity consumption;
- generic `N + 1` store and `N` directed-link construction;
- dense `(partition, hop)` movement events;
- arbitrary-arity machine-open movement ledgers;
- generic structural store-and-forward schedules;
- complete fragment residence and no-teleportation paths;
- arbitrary per-link calibrated affine service laws;
- generic final-hop compute gating and rational modeled residence;
- exact all-store peak sweeps and capacity feasibility;
- compatibility with the existing fixed two-hop interfaces;
- Windows CLI worker-stack hardening.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer-path:ex_z:3:three-hop:48,48,128;schedule-partition-transfer;model-calibrated-partition-service-path:fixture-r2n:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true|0,1,8,1,true|0,1,4,1,true" --name r2n_three_hop
```

Three-hop fixture result:

```text
partitions:                       3 x 16 bytes
stores / links:                  4 / 3
structural timed hops:            9
structural replica episodes:     15
no-teleportation paths:           3
modeled residence episodes:      15
link durations per fragment:      1, 2, 4
structural makespan:               8 abstract units
modeled makespan:                 18
structural store peaks:           96/128, 32/48, 32/48, 96/128 bytes
modeled store0 peak:              96 / 128 bytes at time 1
modeled relay0 peak:              48 /  48 bytes at time 4
modeled relay1 peak:              48 /  48 bytes at time 7
modeled store3 peak:              96 / 128 bytes at time 17
modeled capacity feasible:        true
modeled peak residence:           closed
pipeline edges:                   5
closed scoped obligations:       50
open scoped obligations:         34
evidence source:                  calibration
audit status:                     canonical-and-continuous
```

The path is currently a finite directed linear chain. R2N does not claim
general routing over branching or cyclic topologies. R2O subsequently audited
the full R2A-R2N contract, added negative conformance cases, and froze the
first strategy schemas before R3 search.
