# Research Milestone R1F validation record

Source: first machine-open resource reconstruction in the non-normative R1
phase of `ROADMAP.md`.

Implemented scope:

- immutable, content-addressed
  `ritl.fusion.machine-open-resources/1` records;
- exact binding to an audited R1E fusion candidate;
- registered work rules for ungrouped, unpadded `conv2d`, `relu`, and the
  exact-reference `fused_conv2d_relu` composition;
- explicit typed-primitive and primitive-dependency-depth conventions;
- exact precedence critical paths with no elapsed-time interpretation;
- exact sequential completion-cut logical liveness for source and candidate;
- whole-container logical action-boundary event and payload accounting;
- source and transformed dataflow audits plus canonical record rederivation;
- closed fresh resource-ledger artifact, work, span, peak-residence, and
  critical-path obligations;
- open physical traffic/messages, workspace/full footprint, overlap,
  makespan, schedule, machine, backend, and measurement obligations;
- `fusion-resources` CLI inspection.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- fusion-resources examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --name feature_fusion
```

Tiny-CNN exact machine-open result:

```text
source / transformed actions: 3 / 2
source typed work:             add=789, multiply=864, relu=72
transformed typed work:        add=789, multiply=864, relu=72
source / transformed span:     82 / 82 primitive-depth units
source logical boundary:       4712 bytes / 8 events
transformed logical boundary:  3560 bytes / 6 events
eliminated logical boundary:   1152 bytes / 2 events
source logical peak:           576 bytes
transformed logical peak:      576 bytes
transformed total peak:        2960 bytes including the 2384-byte baseline
resource_status:               machine-open-partial
```

Workspace result: 293 unit tests passed, 0 failed, plus successful doc tests.

The 1,152-byte reduction is a logical action-incidence identity, not a physical
traffic measurement or bound. The primitive span is not latency. R1F makes no
claim about workspace, physical allocation, device placement, messages,
bandwidth, elapsed time, generated code, measured performance, or global
optimality.
