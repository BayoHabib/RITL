# Research Milestone R4G-CPU-C validation record

Implemented scope:

- checked projection from a canonical compatible ONNX Runtime campaign into
  `ritl.strategy.empirical-catalog/1`;
- exact set equality between measured `FusionStrategy` subjects and every R3
  Pareto point, including both frontier and dominated points;
- explicit exclusion of baseline `ExecutionGraph` subjects from the catalog;
- explicit scalar policy `MedianUpperNanoseconds`, exported as
  `median-upper-nanoseconds`, so an even-sized median interval is never
  silently averaged;
- the campaign identity is retained as the empirical evidence commitment;
- the resulting catalog is accepted by the existing R3 ranking evaluator and
  cannot modify analytical Pareto facts or claim global optimality;
- a negative test proves that the older, semantically similar fusion name is
  rejected because its content-addressed `StrategyStep` is not the R3 point.

Canonical tiny-CNN identity chain:

```text
R3 fusion StrategyStep:
  036e67ba69477242f8a7610a9611d407f86ec0c76990b83ed264cecf78cf2d6c
canonical step name:
  search-fuse-a0-a1-v3
strategy binding:
  d6f2d9370357e1ee61994f5b79e4eb50562f51c32c509062531ced09f63c7124
baseline binding:
  b414ac9e9b9c50e99a080f4cf7eb42d225d7849d68d1a3c87a07048a608ba9d0
campaign used by the bridge:
  defdee126810ce11dd58538ed8ef55787e20ab9191758b90e42a9221eb0037e0
R3 Pareto space:
  0d75a22f03adb4d4285b333287fc6d6a970e9b1dd6517474132fa13539dfe824
bridge:
  34c3b1b9313b4ca6b5c14f0b0b85189ce6c86137c7c860a118891bb6878e701b
R3 empirical catalog:
  a757e8d61bdef49c9d942660781fad4452bb7ba798a8ee132d3cbd8eca66c4e2
compatibility:
  4097e2775d060b72664eefd15776e746aa3ecbd30817dd34a19a00db9a7f74f2
```

The reconstructed R3 space contains 48 enumerated entries: 47 prior
rejections and one frontier point. The one measured strategy is exactly that
point, so catalog coverage is complete. The baseline execution fingerprint
`2ef807788d6e91977155327bdd96257f7580aad637095f9eebc44b93ea5ae38b`
is retained as an excluded contextual control.

Local 300-sample observation exported to R3:

```text
step: 036e67ba69477242f8a7610a9611d407f86ec0c76990b83ed264cecf78cf2d6c
median-upper-nanoseconds: 33500
```

This repeat run ranked the fusion ahead of the baseline, unlike the earlier
R4G-CPU-B run. That reversal is retained as evidence of measurement
instability, not promoted to a portable performance conclusion. The subjects
were still measured sequentially from Python without fixed affinity on a very
small CNN.

End-to-end command:

```text
cargo run -q -p ritl-cli -- onnx-runtime-r3-catalog examples/tiny_cnn_walkthrough.ritl --execution layer_by_layer --baseline-model tmp/onnx_cpu/tiny_cnn.onnx --baseline-report tmp/onnx_cpu/campaign-baseline-r3.json --baseline-binding-name "tiny CNN baseline ONNX Runtime binding" --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --step-name search-fuse-a0-a1-v3 --strategy-model tmp/onnx_cpu/tiny_cnn_fused.onnx --strategy-report tmp/onnx_cpu/campaign-fused-r3.json --strategy-binding-name "tiny CNN fused ONNX Runtime binding" --name "tiny CNN ONNX Runtime R3 bridge" --tile-counts 2,3 --sequential-logical-capacity-bytes 1000000 --io-fast-capacity-bytes 1024
```

Mandatory validation commands:

```text
python -m py_compile tools/onnxruntime_collect_tiny_cnn.py
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
```

Result: Python syntax, formatting, all-target workspace check, strict Clippy,
all 359 Rust unit tests, and all workspace doc-tests pass. The end-to-end CLI
bridge was also reconstructed successfully from the two fresh 300-sample
reports.
