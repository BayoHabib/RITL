# RITL

**A language for programming and checking inference strategies.**

RITL (Resource-aware Inference Theory Language) makes data movement part of
the program. You describe what a model computes, then specify how an
execution produces its outputs, which intermediate values it stores, and when
it can move or release them. This lets you compare strategies such as fusion,
tiling, and recomputation across kernel boundaries.

RITL Core 0.1 is a Rust research prototype based on *A Resource Theory of
Inference*. Its resource models expose the hardware assumptions a claim
depends on, including storage capacities, layouts, traffic, and service
rates. The CLI reports semantic checks, modeled costs, and imported
measurements with their respective scopes.

## Try it on a small CNN

Run this from the repository root with Rust and Cargo. The examples were
verified with Rust 1.98.0 on Windows and run without a GPU, Python, or model
downloads.

```sh
cargo run -q -p ritl-cli -- fusion-resources examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --fuse FeatureConv:FeatureRelu:ex_features_linear
```

The model takes an 8×8 grayscale image and produces three class logits.
Its semantic graph contains a feature convolution, a ReLU, and a final
convolution. This excerpt declares the intermediate tensor and the ReLU.

```text
value features_linear : tensor<f64, [B, Hidden, Hfeature, Hfeature]>;
value features : tensor<f64, [B, Hidden, Hfeature, Hfeature]>;
op feature_relu = relu(features_linear) -> features;
```

The baseline execution stores `features_linear` between the first
convolution and the ReLU. The fused execution produces `features` in a
single action. RITL checks safety and exact refinement under the example’s
declared numerical contract, then rebuilds its resource accounting.

| Metric | Layer by layer | Fused Conv+ReLU |
| --- | ---: | ---: |
| Execution actions | 3 | 2 |
| Bytes at logical action boundaries | 4,712 | 3,560 |
| Sequential logical peak above the persistent baseline | 576 B | 576 B |

The eliminated intermediate accounts for 1,152 bytes at action boundaries,
576 bytes written by the producer and 576 read by the consumer. Physical
traffic and execution time depend on the backend and machine. See the
[complete RITL program](examples/tiny_cnn_walkthrough.ritl) and the
[fusion validation record](MILESTONE_R1F_VALIDATION.md).

## Try the LLM scheduling laboratory

```sh
cargo run -q -p ritl-cli -- serving-lab-a --policy all
```

Two requests, B and C, occupy the available KV cache slots. Request A is
waiting for a slot so it can begin prefill. The one-step rollout finishes B
first, frees a slot, and advances the higher-weight request A. The command
prints the actions each policy takes, the change in KV occupancy, and the
actions that become legal at each step.

| Policy | First action | Weighted completion time |
| --- | --- | ---: |
| FCFS | Decode B+C | 12.50 |
| Local pressure | Decode C | 13.50 |
| One-step rollout over FCFS | Decode B | 9.45 |
| Exact Bellman oracle | Decode B | 9.45 |
| Dual rollout over FCFS and weighted singleton service | Decode B | 9.45 |
| Exact completion-order solver | Decode B | 9.45 |

Times are in the declared laboratory units. Both exact policies give
the optimum for this finite instance. The
[serving validation record](MILESTONE_R8A_R9A_SERVING_VALIDATION.md) gives the
request weights, service times, and scope of each claim.

Try `--policy all --weights 4,1,1` to see the two rollout policies make
different decisions. The [serving experiments](SERVING_ROLLOUT.md) explain the
cost calculation and include a case where the dual rollout misses the optimum.
Use `--policy completion-optimal` to reproduce the exact Bellman decisions
with [a direct calculation at request completions](SERVING_COMPLETION.md).
To [test incorrect length estimates](SERVING_FORECAST.md), compare
`--policy estimated-completion --tokens 4,6,3 --estimates 4,3,6`
with `--policy optimal --tokens 4,6,3`.

## What you can explore

- Inspect resolved source, execution actions, and dataflow graphs. Text and
  JSON dumps expose the compiler’s internal representations.
  [HIR guide](HIR_DUMP.md) · [Dataflow guide](DATAFLOW_IR.md)
- Apply supported rewrites and compare their resource effects. The strategy
  pipeline tracks the checks and accounting each rewrite requires.
  [Strategy guide](STRATEGY_IR.md)
- Follow backend experiments covering generated Triton kernels and measured
  ONNX Runtime CPU examples.
  [Triton backend](BACKEND_TRITON.md) · [ONNX Runtime backend](BACKEND_ONNX_RUNTIME.md)

The [Core 0.1 specification](spec/RITL_CORE_0_1_NORMATIVE_CANDIDATE.md)
defines the language contract. The [technical reference](REFERENCE.md) keeps
the full command catalogue and conformance examples. See the
[implementation status](STATUS.md) and [research roadmap](ROADMAP.md) for
the current scope and planned work.

To check the implementation locally, run `cargo test --workspace`.

## License

RITL is available under either the [Apache License 2.0](LICENSE-APACHE)
or the [MIT License](LICENSE-MIT), at your option.
