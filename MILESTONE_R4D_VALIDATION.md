# Research Milestone R4D validation record

Implemented scope:

- strict `ritl.external.triton.benchmark-report/1` JSON input;
- exact R4C compiler-report and R4B lowering linkage;
- machine, host, kernel configuration, logical size, input, and harness
  commitments;
- explicit timer, synchronization, warmup, and measurement protocol;
- retained positive raw nanosecond samples;
- exact integer min, median interval, and max reconstruction;
- separate `NotRun`/`Passed`/`Failed` finite output validation;
- content-addressed `ritl.backend.triton.benchmark-report/1`;
- complete audit through semantic certificate, lowering, compiler artifacts,
  and benchmark report;
- negative tests for zero samples, wrong compiler identity, and altered
  reconstructed statistics;
- no real compilation, hardware execution, or performance claim locally.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- triton-import-benchmark-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --compiler-report examples/r4c_compiler_report_fixture/report.json --benchmark-report examples/r4d_benchmark_report_fixture/report.json --name r4b_tiled_add
```

Synthetic fixture result:

```text
id:                      881e2485d8efbba60789c7b2a9453fe7562418905d6aa386aa7cf9d0d8f2c5f6
compiler report:         4ac1ae91ba833bc3cdd4522ed3e987485ffce4361cfceb6ee15ced9084fc314e
samples ns:              1200, 1000, 1100, 1300
minimum ns:              1000
median interval ns:      1100..1200
maximum ns:              1300
output validation:       Passed (synthetic-test-only)
measurement evidence:    Measurement
execution evidence:      Observed
backend refinement:      Open
translation validation:  Open
```

All values are synthetic importer-test data. The official Triton benchmark
helper can return raw per-run timings with `return_mode="all"`; a future R4E
collector can convert those values to committed integer nanoseconds while
recording the exact toolchain and timing protocol:
https://triton-lang.org/main/python-api/generated/triton.testing.do_bench.html
