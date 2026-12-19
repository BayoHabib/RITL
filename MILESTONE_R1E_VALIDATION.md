# Research Milestone R1E validation record

Source: first functional strategy application in the non-normative R1 phase
of `ROADMAP.md`.

Implemented scope:

- versioned, immutable `ritl.fusion.candidate/1` schema;
- application of an audited R1D transaction without source mutation;
- exact quotient reconstruction for the registered `conv2d` + `relu` pattern;
- removal of the private intermediate execution value, slot, logical
  container, and materialization;
- dense identity remapping with preserved external precedence;
- registered exact-reference `fused_conv2d_relu` execution rule;
- registered grouped NCHW/OIHW convolution access geometry for the fused rule;
- rebuilt materialization, dataflow graph, and rewrite projection;
- fresh slot-safety and weak-forward-simulation certificates;
- closed semantic-composition and exact-reference numerical-equivalence
  obligations;
- explicit open resource, schedule, machine, backend, and measurement
  obligations;
- canonical reconstruction audit and tampering rejection;
- `fusion-candidate` CLI inspection.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- fusion-candidate examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --name feature_fusion
```

Tiny-CNN candidate result:

```text
source actions / execution values / materializations: 3 / 6 / 3
fused actions / execution values / materializations: 2 / 5 / 2
fused logical containers / accesses: 5 / 6
safety explored configurations: 3
weak-simulation product states: 3
candidate_status: rebuilt-and-semantically-certified
full_strategy_status: open
```

Workspace result: 291 unit tests passed, 0 failed, plus successful doc tests.

R1E does not claim rebuilt resource quantities, a physical traffic reduction,
a feasible schedule, a machine binding, generated backend code, measured
performance, or global optimality. Those remain explicit open obligations.
