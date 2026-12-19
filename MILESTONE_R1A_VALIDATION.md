# Research Milestone R1A validation record

Source: the non-normative R1 phase in `ROADMAP.md`.

Implemented scope:

- Rust-native logical container and typed access-relation carriers;
- whole/rectilinear subsets and affine reindexing;
- access multiplicity, proof-qualified parametric domains, and update rules;
- action, materialization, region, precedence, fingerprint, and provenance
  connections;
- deterministic text and structured JSON dumps under `ritl.dataflow/1`;
- conservative whole-container lowering for existing RITL programs;
- the `dataflow-ir` CLI command.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --format json
```

Result: all workspace formatting, compilation, Clippy, and test commands pass.
`cargo test --workspace` runs 276 unit tests with 276 passed, 0 failed, plus
successful doc tests.

Dedicated tests establish that the tiny CNN baseline has six containers,
eight action-boundary accesses, three materialization bindings, one root
region, and two primitive precedence edges. They also reject stale upstream
identity, disconnected materialization, and a symbolic extent without a
positivity proof, and verify deterministic versioned dumps.
The seventh dedicated test checks that structural changes alter the dataflow
fingerprint while source-position changes do not.

No test or dump claims physical traffic, placement, bandwidth, latency, or
machine-relative performance.
