# Research Milestone R1B validation record

Source: declared and registered access geometry within the non-normative R1 phase of
`ROADMAP.md`.

Implemented scope:

- separate conservative, declared, and registered access-geometry provenance;
- grouped NCHW/OIHW convolution geometry with general positive stride and
  dilation and nonnegative padding;
- exact eight-dimensional iteration domain, guarded affine fibres, and
  reindex-image subsets;
- identity-shaped elementwise ReLU geometry;
- audit-time reconstruction of registered relations;
- structured text/JSON exposure through `dataflow-ir --geometry registered`.
- source-level affine `dataflow` declarations lowered through AST and HIR;
- endpoint, extent, rank, affine-linearity, subset, and guard checks;
- partial conservative-to-declared refinement with audit-time relation
  fingerprint verification;
- CLI exposure through `--geometry declared --declaration <name>`.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry registered
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry registered --format json
cargo run -q -p ritl-cli -- dataflow-ir examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --format json
```

Result: formatting, workspace compilation, strict Clippy, and all tests pass.
`cargo test --workspace` runs 285 unit tests with 285 passed, 0 failed, plus
successful doc tests.

Dedicated R1B tests check parsing and HIR lowering of source declarations,
rejection of nonlinear dimension products, partial refinement and declared
relation tampering. Registered-geometry tests check both CNN convolutions and ReLU, the two-term
`ho+kh`/`wo+kw` affine expressions, audit rejection after coefficient
tampering, rejection of an inconsistent strided output shape, and structured
JSON rule names.
The generalized case covers grouped, strided, dilated, padded convolution and
checks `-pad + stride*out + dilation*kernel` exactly.

No result claims physical movement, memory placement, cache behaviour,
bandwidth, latency, or measured performance.
