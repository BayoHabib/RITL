# Research Milestone R4F validation record

Implemented scope:

- exact file export for R4B raw generated source;
- standalone external collector with `preflight`, `self-test`,
  `compiler-report`, and `benchmark-report` commands;
- Linux, package, device, backend, and NVIDIA compute-capability gates;
- CUDA-only initial collector with mandatory `cubin` retention;
- all exposed nonempty JIT compiler stages committed by SHA-256 and byte length;
- deterministic typed inputs and separate input commitment;
- collector-byte and protocol-configured harness commitment shared by
  compatible launch specializations;
- finite exact output comparison and independent evidence commitment;
- all raw `do_bench(return_mode="all")` samples converted to positive integer
  nanoseconds without floating-point statistics in Rust;
- non-overwrite default for report and artifact files;
- strict two-phase R4C-ID-then-R4D workflow;
- no real compiler, device execution, or performance claim locally.

Local validation commands:

```text
python -m py_compile tools/triton_collect_tiled_add.py
python tools/triton_collect_tiled_add.py self-test
python tools/triton_collect_tiled_add.py preflight
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format raw-source --output target/r4f_source_smoke.py --name r4b_tiled_add
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
```

Result: Python syntax and collector self-test pass; the local preflight exits
with the expected unavailable status; formatting, workspace check, strict
Clippy, all 352 Rust unit tests, and all workspace doc-tests pass.

The source smoke file contains 818 bytes and hashes to the existing R4B
commitment:

```text
173d139718754c5dcef93abb41be98281dd8142802125342c650cbde32f9a2b1
```

Observed local preflight:

```text
ready: false
host_os: Windows
triton_import: missing
torch_device: unavailable (PyTorch 2.0.1+cpu)
nvidia_smi_compute_capability: Quadro P1000; cc=6.1
```

This negative result is mandatory and honest. Official Triton currently lists
Linux as the supported platform and NVIDIA compute capability 8.0+ as the
supported NVIDIA hardware floor:
https://github.com/triton-lang/triton#compatibility

Supported-host workflow for each specialization:

```text
# 1. Export exact generated source.
cargo run -q -p ritl-cli -- triton-lower-tiled-add examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --format raw-source --output generated_tiled_add_128.py --name r4b_tiled_add

# 2. Compile and retain the external R4C report/artifacts.
python tools/triton_collect_tiled_add.py compiler-report --source generated_tiled_add_128.py --entry tiled_add_kernel --dtype f64 --element-count 1 --block-size 128 --num-warps 4 --output-dir collected/compiler-128

# 3. Import with RITL and copy the printed compiler-report ID.
cargo run -q -p ritl-cli -- triton-import-compiler-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --report collected/compiler-128/report.json --name r4b_tiled_add

# 4. Benchmark using that exact ID.
python tools/triton_collect_tiled_add.py benchmark-report --source generated_tiled_add_128.py --entry tiled_add_kernel --dtype f64 --element-count 1 --block-size 128 --num-warps 4 --compiler-report-id <R4C_ID> --warmup-ms 25 --measurement-ms 100 --output-dir collected/benchmark-128

# 5. Import with RITL; repeat for another specialization, then build R4E.
cargo run -q -p ritl-cli -- triton-import-benchmark-report examples/tiled_add_weak_simulation.ritl --claim tiled_add_exact --actions Partial0,Partial1,Finalize --module generated_tiled_add --entry tiled_add_kernel --block-size 128 --num-warps 4 --compiler-report collected/compiler-128/report.json --benchmark-report collected/benchmark-128/report.json --name r4b_tiled_add
```

The official benchmark helper documents that `return_mode="all"` returns the
raw per-run millisecond timings:
https://triton-lang.org/main/python-api/generated/triton.testing.do_bench.html

R3 integration remains deliberately open. R4E compares backend
specializations of one certified fragment, whereas the R3 empirical catalog
orders distinct complete strategy-step identities. Copying an R4E rank into
R3 would conflate these scopes. R4G must establish a common whole-strategy
measurement boundary before that bridge is admitted.
