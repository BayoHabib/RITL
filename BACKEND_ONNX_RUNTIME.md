# ONNX Runtime CPU backend boundary

The initial CPU slice binds one complete RITL `ExecutionGraph` to one exact
ONNX byte stream, runs that stream through ONNX Runtime's
`CPUExecutionProvider`, and imports a strict external benchmark report. The
collector is not part of the trusted Rust core.

## Artifact chain

```text
RITL ExecutionGraph
        +
exact ONNX model bytes
        |
        v
ritl.backend.onnx-runtime.binding/1
        +
external CPU execution report
        |
        v
ritl.backend.onnx-runtime.benchmark/1
```

The binding commits to the complete `execution_graph_hash`, model SHA-256, and
model byte length. It does not infer translation correctness from matching
names or successful execution:

```text
translation_validation: Open
backend_refinement: Open
```

The benchmark import checks the binding and execution fingerprints, exact
model bytes, runtime/provider and host declarations, session policy, input and
harness commitments, every positive raw timing sample, and finite passing
output validation. It reconstructs integer min, exact median interval, and
max. Execution becomes `Observed`; neither measurement nor output comparison
becomes a semantic proof.

## Initial tiny-CNN lowering

`tools/onnxruntime_collect_tiny_cnn.py` builds this graph:

```text
image:f64 -------- Cast(f32) --+
Wfeature:f64 ----- Cast(f32) --+--> Conv --> ReLU --+
Wclass:f64 ------- Cast(f32) -----------------------+--> Conv --> Cast(f64) --> logits
```

The casts are mandatory and explicit in this first local realization because
ONNX Runtime 1.26's CPU provider has no implementation for the fixture's
`Conv` in `f64`. The report therefore records:

```text
numerical_lowering: f64-input-f32-compute-f64-output
```

The collector compares the three output logits with an independent direct
NumPy `f64` convolution. This is finite validation for one deterministic input
and parameter set. It does not close the general numerical relation.

## Reproducible local workflow

Install the two external Python packages if needed:

```text
python -m pip install onnx onnxruntime
```

Build the deterministic model:

```text
python tools/onnxruntime_collect_tiny_cnn.py build-model --output collected/onnx/tiny_cnn.onnx
```

Obtain the binding and execution identities:

```text
cargo run -q -p ritl-cli -- onnx-runtime-binding examples/tiny_cnn_walkthrough.ritl --execution layer_by_layer --model collected/onnx/tiny_cnn.onnx --name "tiny CNN ONNX Runtime binding" --format json
```

Pass the printed IDs to the untrusted collector:

```text
python tools/onnxruntime_collect_tiny_cnn.py benchmark-report --model collected/onnx/tiny_cnn.onnx --binding-id <BINDING_ID> --execution-fingerprint <EXECUTION_FINGERPRINT> --report collected/onnx/report-disabled.json --optimization disabled --intra-op-threads 1 --inter-op-threads 1 --warmup-iterations 20 --samples 100
```

Import and recursively audit the report:

```text
cargo run -q -p ritl-cli -- onnx-runtime-import-benchmark examples/tiny_cnn_walkthrough.ritl --execution layer_by_layer --model collected/onnx/tiny_cnn.onnx --report collected/onnx/report-disabled.json --binding-name "tiny CNN ONNX Runtime binding" --name "tiny CNN ORT CPU disabled optimization"
```

Repeat with `--optimization all --optimized-model <file>` to retain and commit
the optimized model. An optimized ONNX model is machine/runtime-specific
backend output, not a portable semantic replacement for the source model.

Build and bind the explicit fusion strategy:

```text
python tools/onnxruntime_collect_tiny_cnn.py build-model --output collected/onnx/tiny_cnn_fused.onnx --realization fused
cargo run -q -p ritl-cli -- onnx-runtime-strategy-binding examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --step-name search-fuse-a0-a1-v3 --model collected/onnx/tiny_cnn_fused.onnx --name "tiny CNN fused ONNX Runtime binding" --format json
```

Use that command's binding and realized-execution fingerprints to collect the
strategy report. For a structural baseline-versus-fusion campaign, collect
both with `--optimization disabled` and identical thread, warmup, sample, and
memory-policy options, then run `onnx-runtime-strategy-campaign`. The complete
checked invocation used locally is recorded in
`MILESTONE_R4G_CPU_B_VALIDATION.md`.

## R3 empirical bridge and next step

R4G-CPU-B additionally binds one complete rebuilt `FusionStrategyStep`, its
source and realized executions, Dataflow boundary, and exact fused model. The
collector can build either `--realization baseline` or `--realization fused`;
the latter uses `com.microsoft::FusedConv` with a ReLU activation. A compatible
campaign can empirically order the baseline and this exact strategy while
stating both `global_optimality_claim: none` and
`analytical_pareto_effect: none`.

The local campaign deliberately disables ORT graph optimization. Otherwise ORT
could fuse the baseline itself and erase the structural distinction that the
campaign is intended to measure. The fused strategy was slower for the tiny
fixture; this observation is retained as backend-relative evidence, not used
to invalidate its proven logical materialization change.

R4G-CPU-C adds `onnx-runtime-r3-catalog`. It reconstructs and audits the full
R3 candidate-to-Pareto chain, then requires exact set equality between all R3
points and measured fusion-strategy subjects. The tiny-CNN search has one
point, `search-fuse-a0-a1-v3`, so the canonical fusion measurement completely
covers it. The bridge exports the upper median order statistic with unit
`median-upper-nanoseconds`; its campaign ID is the external evidence
commitment. The older hand-named fusion is rejected despite having the same
rewrite parameters because its content-addressed step identity differs.

The baseline remains an `ExecutionGraph`, not an R3 `StrategyStep`. It is
therefore preserved in the bridge as an explicitly excluded contextual
control, never inserted into the empirical catalog. Exact commands and
identities are recorded in `MILESTONE_R4G_CPU_C_VALIDATION.md`.

The next CPU slice should represent the baseline as an explicit R3 alternative
and cover multiple strategy or pipeline identities. A later oneDNN collector
will expose primitive descriptors, layout propagation, explicit reorders,
fusion post-operations, and scratchpad ownership instead of delegating all
such choices to ONNX Runtime.
