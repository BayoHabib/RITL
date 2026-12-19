# Triton backend boundary

Research Milestone R4A introduces the registry boundary. Research Milestone
R4B adds one deliberately narrow generated-source lowering. Neither milestone
yet compiles, executes, or benchmarks Triton kernels.

## Artifact chain

```text
ExactRefinementCertificate
          +
ExecutionGraph action or fragment
          |
          v
ritl.backend.triton.binding/1
          +
ritl.backend.triton.implementation/1
          |
          v
ritl.backend.triton.registry/1
```

An implementation record declares a Python module, Triton entry point, source
SHA-256 commitment, and the `ritl.backend.triton.boundary-values/1` logical ABI.
The source itself remains external to the registry.

A target may be one certified action or a canonical sorted multi-action
fragment. Every action must be present in the exact Execution identity and
covered by the supplied exact certificate. Direct-construction action mappings
and checked weak-simulation summaries are both accepted as coverage evidence.

## Derived logical ABI

RITL derives, rather than trusts, the boundary:

- inputs are precondition/call values used by the target but not produced by
  it;
- outputs are values produced by the target and consumed by an outside action
  or final decoder;
- fragment-internal values are excluded;
- input and output identities are ordered canonically.

This is a logical value ABI. It does not yet determine pointers, strides,
blocks, warps, layouts, device placement, launch grids, or scalar metadata.
R4B supplies those fields only for its initial registered tiled-add rule.

## Evidence boundary

Registry output keeps the relevant claims separate:

```text
semantic_evidence=DerivedProof
backend_refinement=Open
compiler_evidence=Absent
```

The implementation declaration uses `TrustedDefinition` provenance for the
module/entry/source identity only. It is not evidence that the source realizes
the semantic target. A compiler result or successful launch would also not, by
itself, establish semantic refinement.

The target fingerprint excludes the Triton implementation identity. Future
CUDA, MLIR, CPU, or other backend registries can therefore bind the same
certified target without changing its identity.

## R4B tiled-add lowering

The initial recognizer requires an exact weak-simulation certificate covering
one complete `TileAddPartial* + TileAddFinalize` family. It rejects incomplete
families, mixed semantic operations, unordered or mismatched partials,
different boundary signatures, unsupported element types, and invalid Python
entry names. The initial supported logical element types are `f16`, `bf16`,
`f32`, and `f64`.

The lowering policy explicitly fixes a positive power-of-two `BLOCK_SIZE` and
`num_warps`. The generated module contains a masked one-dimensional addition
kernel and a fixed-shape launch wrapper. Exact source bytes are committed with
SHA-256 in `ritl.backend.triton.generated-source/1`. The complete
`ritl.backend.triton.tile-add-lowering/1` identity also commits to policy,
certified binding, tile count, type, shape, and element count.

Audit reruns the recognizer and generator from the certificate and Execution
graph. It detects source or metadata substitution, but deliberately reports:

```text
semantic_evidence=DerivedProof
backend_refinement=Open
translation_validation=Open
compiler_evidence=Absent
```

This means that source construction and integrity are established, while
semantic equivalence of the generated program, Triton compilation, device
execution, and performance remain separate obligations.

## R4C compiler-report import

R4C consumes a UTF-8 JSON report with schema
`ritl.external.triton.compiler-report/1`. The report declares:

```text
Triton and Python versions
backend, target architecture, warp size, and driver version
kernel name and generated-source SHA-256
BLOCK_SIZE, num_warps, num_stages, and shared-memory bytes
compiler stages with relative file, SHA-256, and byte length
```

Unknown JSON fields are rejected. The source hash, kernel name, block size,
and warp count must equal the audited R4B lowering. CUDA reports require a
`cubin` stage; HIP reports require `hsaco`. Artifact paths must be relative and
cannot contain `.` or `..` components. The CLI reads each file relative to the
report, recomputes its length and SHA-256, and rejects missing, extra,
duplicated, empty, or altered payloads.

The resulting `ritl.backend.triton.compiler-report/1` identity commits to the
exact lowering, source, raw report, environment, specialization, metadata, and
ordered artifacts. Re-audit requires the same report and artifact bytes and
also reconstructs the semantic certificate and R4B lowering.

```text
compiler_evidence=Imported
backend_refinement=Open
translation_validation=Open
```

`Imported` means that RITL has integrity-checked an externally produced report.
It does not authenticate the compiler, prove that the binary implements the
source, prove that the source refines RITL semantics, or provide execution and
performance evidence.

The official Triton compiler exposes metadata and generated assembly stages on
its compiled-kernel result. The R4C envelope intentionally avoids making that
Python API part of RITL's trusted Rust core:
https://github.com/triton-lang/triton/blob/main/python/triton/compiler/compiler.py

The checked repository fixture under `examples/r4c_compiler_report_fixture`
contains plain synthetic payloads and is not a compiler output. It validates
only the importer and CLI path.

## R4D benchmark-report import

R4D consumes `ritl.external.triton.benchmark-report/1`. It binds one exact R4C
compiler report to device name/UUID, backend, target, driver, host OS/arch,
kernel specialization, logical element count, input and harness SHA-256,
timer, synchronization protocol, warmup/measurement durations, and every raw
positive nanosecond sample.

RITL reconstructs integer minimum, median interval, and maximum. For an even
sample count the two central values remain an interval rather than being
silently averaged. Output validation has a separate status and evidence
commitment. Passed finite cases do not establish universal equivalence.

```text
measurement_evidence=Measurement
compiler_evidence=Imported
execution_evidence=Observed
backend_refinement=Open
translation_validation=Open
```

The repository fixture under `examples/r4d_benchmark_report_fixture` is
synthetic and not a hardware measurement.

## R4E compatible benchmark campaigns

R4E accepts at least two distinct R4D reports only if they describe the same
comparison context. Exact compatibility covers Triton/Python/compiler target,
warp and driver declarations, device and host identity, kernel, logical
element count, input and harness commitments, timer and synchronization, and
warmup/measurement durations. Block size may differ because it identifies the
realization being compared. Every candidate must have passed its finite output
validation.

The content-addressed `ritl.backend.triton.benchmark-campaign/1` record retains
each full lowering/compiler/benchmark chain and ranks compatible observations
deterministically by median upper bound, median lower bound, minimum, maximum,
then benchmark identity. Equal timing keys receive the same rank.

```text
claim_scope=observed-compatible-candidates-only
global_optimality_claim=none
```

This is empirical ordering, not semantic proof, analytical dominance, or
global optimization. The fixtures under `examples/r4e_*_fixture` are synthetic
and exercise only import, compatibility, ranking, and audit behavior.

## R4F supported-hardware collector

`tools/triton_collect_tiled_add.py` is an external evidence producer, not part
of the trusted Rust core. Its `preflight` requires Linux, importable Triton and
PyTorch, a visible CUDA device, and NVIDIA compute capability 8.0 or newer.
The first collector version intentionally does not claim HIP support.

The compiler phase calls the generated JIT kernel's warmup path, saves every
exposed nonempty compiler stage, and requires `cubin`. The benchmark phase
uses deterministic CPU-generated inputs, compares the observed device result
with the exact CPU tensor result, and retains every raw timing returned by
`triton.testing.do_bench(return_mode="all")`. Milliseconds are converted with
decimal round-half-up to positive integer nanoseconds. Input, harness, and
finite-validation bytes receive independent commitments.

The workflow is intentionally two-phase because the R4D external report must
name the content-addressed R4C report ID assigned by the Rust importer:

```text
collector compiler-report -> RITL R4C import -> compiler report ID
compiler report ID + collector benchmark-report -> RITL R4D import
two or more compatible R4D imports -> RITL R4E campaign
```

The exact source export uses `--format raw-source --output`; the printed
SHA-256 must equal the R4B generated-source commitment. Existing files are not
overwritten by the collector without `--force`.

Official API references:

- https://triton-lang.org/main/python-api/generated/triton.testing.do_bench.html
- https://github.com/triton-lang/triton/blob/main/python/triton/runtime/jit.py
- https://github.com/triton-lang/triton/blob/main/python/triton/compiler/compiler.py

The local Quadro P1000 has compute capability 6.1 and is outside the official
NVIDIA support floor. Local R4F validation is therefore a negative preflight,
source-integrity check, collector self-test, and Rust workspace validation—not
a compilation or benchmark.
