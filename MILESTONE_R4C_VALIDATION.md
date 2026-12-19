# Research Milestone R4C validation record

Implemented scope:

- strict external `ritl.external.triton.compiler-report/1` JSON schema;
- rejection of unknown fields and malformed compiler metadata;
- exact binding to the R4B lowering and generated-source SHA-256;
- exact entry-point, block-size, and warp-count specialization checks;
- retained Triton, Python, backend, target, warp-size, and driver declarations;
- safe report-relative artifact paths;
- recomputed raw-report and per-artifact SHA-256/byte lengths;
- unique stages and exact payload-file set;
- required nonempty `cubin` for CUDA or `hsaco` for HIP;
- content-addressed `ritl.backend.triton.compiler-report/1` import;
- complete reconstruction audit through the semantic certificate and R4B;
- negative tests for changed source, changed artifact bytes, and changed
  imported metadata;
- `ritl triton-import-compiler-report` CLI surface;
- explicit separation of imported compiler evidence from backend refinement,
  translation validation, execution, and measurement.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- triton-import-compiler-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --report examples/r4c_compiler_report_fixture/report.json --name r4b_tiled_add
```

Synthetic CLI fixture result:

```text
schema:                  ritl.backend.triton.compiler-report/1
id:                      4ac1ae91ba833bc3cdd4522ed3e987485ffce4361cfceb6ee15ced9084fc314e
lowering:                5fafea92503876cf892e3006f6c19b7d17d3c987d8941089abb2481ac9f952d1
source SHA-256:           173d139718754c5dcef93abb41be98281dd8142802125342c650cbde32f9a2b1
report SHA-256:           d546074b142cc8786cda71dff5b9a8ab8356166a5370db1ffaf6bc325d8ac55e
declared backend/target:  cuda / sm_test
artifact stages:         cubin, ttir
compiler evidence:       Imported
backend refinement:      Open
translation validation:  Open
```

This fixture is deliberately marked `synthetic-test-only`. Its `.cubin` file
is plain non-executable test data. It demonstrates integrity checking and must
not be cited as evidence that Triton compiled the generated source.

No real compiler run is claimed locally. The installed Quadro P1000 is Pascal
compute capability 6.1, while current upstream Triton documents Linux and
NVIDIA compute capability 8.0+ as its supported platform/hardware boundary:
https://github.com/triton-lang/triton#compatibility

The next boundary is R4D: hardware execution and benchmark records with exact
machine, toolchain, configuration, sample, and measurement provenance.
