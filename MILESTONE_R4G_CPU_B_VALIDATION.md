# Research Milestone R4G-CPU-B validation record

Implemented scope:

- content-addressed binding for one complete rebuilt `FusionStrategyStep`;
- binding retains the strategy-step identity, source and realized execution
  fingerprints, source/output Dataflow identities, and exact ONNX model bytes;
- deterministic fused tiny-CNN realization using the ONNX Runtime
  `com.microsoft::FusedConv` CPU operator with `activation=Relu`;
- strategy-specific report import and recursive strategy/model/report audit;
- compatible baseline-versus-strategy campaign with deterministic empirical
  ranks;
- campaign compatibility fixes runtime, provider, host, model IR/opset,
  numerical lowering, optimizer, threading, memory policy, input, collector,
  timing protocol, sample count, and validation protocol;
- empirical order cannot alter analytical Pareto facts and carries no global
  optimality claim;
- direct insertion into the R3 empirical catalog remains open.

Strategy identity chain:

```text
strategy step:
  61d3c55c907ffe8bff70b3d32f657191e50fa3959d56cf0adc375b1461d7eb2a
source ExecutionGraph:
  2ef807788d6e91977155327bdd96257f7580aad637095f9eebc44b93ea5ae38b
realized ExecutionGraph:
  833d4eab4494468ad66b5a86f4c767f5e5e2276b0192ed4d8130230a4a439cb3
fused ONNX model:
  7b5cfea4ed09ccbc5e9dfcbc29746a61c5f1293bd7f2e4963e7b4119a607f4a0
fused ONNX bytes: 918
strategy binding:
  d2e1b1c17d2aa59d0a77d429b186933fb2dbd82ff720be7d6feccbcfec1ac78f
```

The baseline model contains separate standard ONNX `Conv` and `Relu` nodes.
The strategy model contains one `com.microsoft::FusedConv` node. Both retain
the same logical `f64` ABI and explicit `f32` compute lowering. ORT graph
optimizations were disabled so the baseline could not be fused independently
by the runtime.

Compatible local protocol:

```text
provider: CPUExecutionProvider
execution mode: sequential
intra/inter-op threads: 1 / 1
CPU arena and memory pattern: enabled
warmup iterations: 50
retained samples per subject: 300
input: 066a29bfcbe3c98a40778ff8f3741f978c5be1cb3c45a2efc61fbe28253b04e9
collector: 8c9de198da58d365bc8883c3498538afd311cb423023723f8a503c7fb73131a3
output validation: Passed for both subjects
```

Observed timings:

```text
baseline ExecutionGraph:
  minimum: 29,100 ns
  median interval: 33,800..33,800 ns
  maximum: 156,400 ns

fuse-conv2d-relu StrategyStep:
  minimum: 39,200 ns
  median interval: 113,800..113,900 ns
  maximum: 574,900 ns
```

Campaign reconstruction:

```text
campaign: 1be34081f3787de1b8826848e7d0be4927908672fe4d5a809a0bf15d26c2a423
compatibility: 4097e2775d060b72664eefd15776e746aa3ecbd30817dd34a19a00db9a7f74f2
rank 1: baseline ExecutionGraph
rank 2: fusion StrategyStep
global_optimality_claim: none
analytical_pareto_effect: none
```

This negative performance result is retained rather than explained away. It
shows that eliminating one logical intermediate does not imply a latency win:
operator implementation, layout choice, fixed dispatch overhead, and problem
size remain machine/backend-relative. The run is still not a controlled
statistical experiment: subjects were measured sequentially, Python dispatch
is included, no affinity was fixed, and the CNN is exceptionally small.

Validation commands:

```text
python -m py_compile tools/onnxruntime_collect_tiny_cnn.py
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
```

Result: Python syntax, formatting, all-target workspace check, strict Clippy,
all 357 Rust unit tests, and all workspace doc-tests pass.
