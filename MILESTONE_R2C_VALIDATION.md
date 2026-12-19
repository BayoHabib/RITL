# Research Milestone R2C validation record

Source: second applied strategy rule and first heterogeneous pipeline in the
non-normative R2 phase of `ROADMAP.md`.

Implemented scope:

- `TileAdd { action, count }` content-addressed rewrite transactions;
- checked two-input/one-output incidence, `count >= 2`, and exact coordinate
  divisibility;
- private-field `ritl.tiling.candidate/1` reconstructed candidates;
- deterministic expansion into registered partial/finalize execution actions;
- explicit tile auxiliary values, slots, precedences, and materializations;
- rebuilt registered Dataflow and rewrite projection;
- fresh exact safety and weak-forward-simulation certificates;
- private-field `ritl.tiling.machine-open-resources/1` records;
- exact pointwise work partition and reconstructed primitive span/liveness;
- typed tiling strategy steps under `ritl.strategy.step/1`;
- generic fusion-or-tiling strategy pipelines;
- exact heterogeneous boundary audit and cumulative scoped obligations;
- `strategy-pipeline --steps` CLI syntax;
- the `examples/fusion_tiling_walkthrough.ritl` end-to-end fixture.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- strategy-pipeline examples/fusion_tiling_walkthrough.ritl --plan fusion_tiling_values --geometry registered --steps "fuse:Conv:Relu:ex_z;tile:Add:2" --name fusion_then_tiling
```

Heterogeneous pipeline result:

```text
steps:                       2
step kinds:                  fuse-conv2d-relu -> tile-add
exact intermediate edges:    1
closed scoped obligations:  32
open scoped obligations:    20
source pointwise additions: 72
tiled pointwise additions:  72
tile partial actions:         2
tile finalize actions:        1
final execution actions:      4
final materialized values:    4
audit_status:                canonical-and-continuous
pipeline_status:             partial
```

The current rule is deliberately equal-coordinate and requires exact
divisibility. Tile execution values retain the full logical tensor signature
needed by the registered weak-summary rule, while their declared
materialization footprints represent disjoint equal tile payloads. The
whole-container Dataflow boundary ledger is consequently conservative for
these auxiliaries and is not a physical-traffic claim.

R2C does not yet choose a tile count, prove machine capacity, create a physical
movement plan, lower to a backend, or measure performance. It validates one
declared tiling strategy and preserves those later obligations as open.

Workspace result: 301 unit tests passed, 0 failed, plus successful doc tests.
