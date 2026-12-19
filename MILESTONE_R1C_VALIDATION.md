# Research Milestone R1C validation record

Source: explicit rewrite projection and visualization within the
non-normative R1 phase of `ROADMAP.md`.

Implemented scope:

- audited action records embedded in logical `DataflowGraph`;
- versioned `ritl.dataflow.rewrite/1` projection;
- stable typed action, logical-store, and access-node identities;
- directional read, write, update, and primitive-precedence arcs;
- source-fingerprint binding and canonical reconstruction audit;
- deterministic Graphviz DOT adapter and CLI exposure;
- preservation of the logical/physical boundary.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --format dot
```

Workspace result: 287 unit tests passed, 0 failed, plus successful
doc tests.

Dedicated R1C tests check the exact tiny-CNN projection counts (3 actions,
6 logical stores, 8 access nodes, 18 arcs), read/write direction, deterministic
DOT output, source-schema identity, and audit rejection after projection
tampering.

The projection contains no physical allocation, address, store level, device,
route, transfer, bandwidth, latency, or measurement claim.
