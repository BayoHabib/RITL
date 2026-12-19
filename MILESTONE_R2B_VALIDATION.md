# Research Milestone R2B validation record

Source: first composable typed strategy pipeline in the non-normative R2 phase
of `ROADMAP.md`.

Implemented scope:

- immutable, content-addressed `ritl.strategy.pipeline/1` schema;
- ordered ownership of complete R2A steps and all nested R1 artifacts;
- exact Dataflow fingerprint compatibility on every adjacent boundary;
- typed edge provenance for the producing and consuming steps;
- `(introducing step ID, obligation)` cumulative keys;
- disjoint and exhaustive scoped closed/open obligation sets;
- recursive step audit using each preceding candidate as the next source;
- canonical reconstruction, mismatch detection, and tampering rejection;
- a two-layer CNN fixture with two independently applied fusions;
- `strategy-pipeline` CLI inspection.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- strategy-pipeline examples/two_fusions_walkthrough.ritl --plan two_fusions_activations --geometry registered --fusions "Conv1:Relu1:ex_z1;Conv2:Relu2:ex_z2" --name two_fusions
```

Two-fusion pipeline result:

```text
steps:                       2
exact intermediate edges:    1
closed scoped obligations:  32
open scoped obligations:    20
Traffic obligations:         2 distinct scoped entries
final execution actions:     2 fused actions
final materialized values:   2 retained values
audit_status:                canonical-and-continuous
pipeline_status:             partial
```

R2B composes any nonempty sequence of the currently implemented typed fusion
step. It does not yet provide heterogeneous transformation rules, physical
traffic, machine schedules, backend code, or measurements. Those facts remain
open rather than being inferred from structural pipeline validity.

Workspace result: 297 unit tests passed, 0 failed, plus successful doc tests.
