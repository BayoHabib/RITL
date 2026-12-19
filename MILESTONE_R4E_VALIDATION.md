# Research Milestone R4E validation record

Implemented scope:

- content-addressed `ritl.backend.triton.benchmark-campaign/1`;
- two-or-more distinct R4B lowerings with complete R4C/R4D identities;
- exact compiler, target, machine, host, logical-input, harness, and timing
  compatibility checks;
- mandatory passed finite output validation for every candidate;
- deterministic ordering by exact integer timing statistics and identity;
- tie-aware empirical ranks;
- full reconstruction audit and canonical campaign rejection;
- explicit `observed-compatible-candidates-only` scope;
- explicit absence of a global-optimality claim;
- negative tests for incompatible inputs, duplicate/canonical substitution,
  failed output validation, tied ranks, and modified ranks;
- no real compilation, hardware execution, or performance claim locally.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- triton-benchmark-campaign examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --num-warps 4 --a-block-size 128 --a-compiler-report examples/r4c_compiler_report_fixture/report.json --a-benchmark-report examples/r4d_benchmark_report_fixture/report.json --b-block-size 256 --b-compiler-report examples/r4e_compiler_256_fixture/report.json --b-benchmark-report examples/r4e_benchmark_256_fixture/report.json --name r4b_tiled_add --campaign-name r4e_synthetic_tiled_add
```

Result: formatting, workspace check, strict Clippy, 352 workspace unit tests,
and all workspace doc-tests pass.

Synthetic fixture result:

```text
campaign id:            7c1e3987c0cfee905cfb65bcb2865ebf7eff09d3b1e03c7e05fcee92b9714b08
compatibility id:       6fd4cb3a83ab8864578b16f92ba4ebd4c09cacb2dce335254ecee2a26b92bd0f
candidates:             2
rank 1 block size:      256
rank 1 median interval: 750..800 ns
rank 2 block size:      128
rank 2 median interval: 1100..1200 ns
measurement evidence:  Measurement
claim scope:            observed-compatible-candidates-only
global optimum:         not claimed
```

All values are synthetic importer-test data. Triton's official benchmark
helper supports retaining raw per-run timings with `return_mode="all"`; a
supported-hardware collector can convert them to committed integer nanoseconds
without replacing the existing provenance boundary:
https://triton-lang.org/main/python-api/generated/triton.testing.do_bench.html
