# Research Milestone R4G-CPU-A validation record

Implemented scope:

- new safe Rust crate `ritl-backend-onnx`;
- content-addressed binding between one complete `ExecutionGraph` and exact
  ONNX bytes;
- strict `ritl.external.onnx-runtime.benchmark/1` import schema;
- reconstruction of binding, execution, model, raw-report, input, harness,
  optimized-model, and finite-validation commitments;
- exact retention of all positive integer nanosecond samples and reconstructed
  min/median interval/max;
- explicit ONNX Runtime provider, optimizer, threading, execution-mode,
  memory-arena, and memory-pattern policy;
- deterministic tiny-CNN ONNX model builder and CPU collector;
- independent direct NumPy `f64` output reference;
- CLI binding and benchmark-import commands;
- translation validation and backend refinement remain `Open`;
- no R3 empirical-catalog insertion or global performance claim.

Local environment:

```text
host: Windows-10-10.0.26200-SP0 / AMD64
cpu: Intel64 Family 6 Model 158 Stepping 10, GenuineIntel
logical processors: 12
onnx: 1.22.0
onnxruntime: 1.26.0
provider: CPUExecutionProvider
```

Deterministic identities:

```text
ExecutionGraph: 2ef807788d6e91977155327bdd96257f7580aad637095f9eebc44b93ea5ae38b
ONNX model: a5adb7ebb535f4917c250f05becd674dc00957f9422aa34b75dc7bcacd84ee65
ONNX bytes: 869
binding: 4e855c1e4cec6a8fc828d734fcfb50e369622490658e4a2744576328414817fe
input bundle: 066a29bfcbe3c98a40778ff8f3741f978c5be1cb3c45a2efc61fbe28253b04e9
collector: d3994a31f0acd757e0a75262c127917bab1c6648533c365ee6f7e516aa3680de
```

The first attempted direct `f64` ONNX graph was correctly rejected by ONNX
Runtime:

```text
NOT_IMPLEMENTED: Could not find an implementation for Conv(11)
```

The accepted model explicitly casts logical `f64` inputs and parameters to
`f32`, computes both convolutions in `f32`, and casts logits back to `f64`.
The numerical lowering is part of every report. Against the independent `f64`
reference, both runs observed:

```text
cases: 3 logits
maximum absolute error: 3.3079815719982975e-8
maximum relative error: 9.322652995670972e-7
absolute tolerance: 1e-5
relative tolerance: 1e-5
status: Passed
```

Local single-thread sequential observations, 20 warmups and 100 retained
samples:

```text
ORT optimization disabled:
  report: 1b973c3c8b86a662e3bf448ba6e393611210a2e690adc46684040515e63c9948
  minimum: 29,700 ns
  median interval: 35,000..35,000 ns
  maximum: 86,700 ns

ORT optimization all:
  report: 0fb679963860478f51170b6e4a2d81e715ec1c90ed4b05724c34d3bbfe391882
  minimum: 40,800 ns
  median interval: 84,100..84,500 ns
  maximum: 277,800 ns
  optimized model: 8803f86d0ac2cd46507a6e57ac16954918107b127a89b6e7c8abfaa3ba401b43
```

These are real local observations but not a statistically controlled campaign:
the runs were sequential, the workload is extremely small, Python call
overhead is included, and no process affinity or OS-noise control was applied.
They must not be presented as a general ORT speedup.

Validation commands:

```text
python -m py_compile tools/onnxruntime_collect_tiny_cnn.py
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
```

Result: formatting, all-target workspace check, strict Clippy, all 355 Rust
unit tests, and all workspace doc-tests pass.

R4G is not complete. This slice binds one baseline whole execution, not a
complete transformed `StrategyStep`; the latter remains mandatory before R3
empirical ranking can consume backend measurements.
