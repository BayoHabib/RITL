# Research Milestone R3C validation record

Implemented scope:

- content-addressed `ritl.strategy.feasibility-policy/1` records;
- content-addressed `ritl.strategy.feasibility-space/1` records;
- exact R3B candidate-space and policy identity binding;
- positional preservation of all proposal and rule rejections;
- independent capacity and numerical assessments for admitted steps;
- exact comparison of transformed sequential logical peak with an optional
  compatible envelope;
- closed numerical-equivalence obligation evidence reuse;
- explicit `Admissible`, `Infeasible`, and `Open` combined states;
- full R3A -> R3B -> R3C reconstruction during audit;
- source-space, policy, entry, and space substitution rejection;
- `ritl strategy-feasibility` CLI surface;
- no cost ranking, Pareto pruning, physical-capacity, latency, or optimality
  claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-feasibility examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --sequential-logical-capacity-bytes 64 --name r3c_layout_feasibility
```

Primary fixture result:

```text
schema:                 ritl.strategy.feasibility-space/1
id:                     4b1a4daaf368b6023463babae566353e0eea46084fd9fd98e1ff5c5b2f15939a
entries:                16
preserved rejections:   13
admissible:              3
infeasible:              0
open:                    0
ranking scope:          none
```

Each admitted step has an exact 48-byte transformed sequential logical peak,
which is within the declared 64-byte envelope, and closed exact numerical
equivalence evidence. Two discriminating runs are also covered by Rust tests:

```text
capacity omitted:  admissible=0, infeasible=0, open=3
capacity 32 bytes: admissible=0, infeasible=3, open=0
```

An above-envelope result proves infeasibility only for the declared
sequential-logical-peak coordinate. It is not evidence about a physical store,
GPU, cache, backend, or measured execution. R3D is the next boundary.
