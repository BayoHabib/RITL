# Research Milestone R1D validation record

Source: immutable strategy transactions and explicit invalidation discipline
within the non-normative R1 phase of `ROADMAP.md`.

Implemented scope:

- versioned `ritl.rewrite.transaction/1` transaction schema;
- immutable public API with private fields and content identity;
- exact binding to the source `DataflowGraph` fingerprint;
- typed fusion operation and five-node R1C selection;
- seven source-local structural precondition witnesses;
- retained/invalidated artifact manifest;
- reuse of Chapter 4 scheduling, structural, and storage rebuild closure;
- explicit open semantic, numerical, artifact, and resource obligations;
- canonical audit, stale-source rejection, and tampering rejection;
- CLI inspection with an explicit not-applied status.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- dataflow-rewrite examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --name feature_fusion
```

Workspace result: 289 unit tests passed, 0 failed, plus successful
doc tests.

Dedicated R1D tests check the exact CNN selection, all manifest categories,
open obligations, deterministic audit, stale-source rejection, identity
tampering, invalid action pairs, wrong intermediates, and shared consumers.

R1D does not apply fusion, certify semantic preservation, claim numerical
equivalence, rebuild resource quantities, bind a machine, compile a backend,
or reuse old measurements.
