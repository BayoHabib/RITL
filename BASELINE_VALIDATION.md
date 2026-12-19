# RITL master baseline validation

Date: 2026-08-23  
Normative source: *A Resource Theory of Inference*, revision 1.8 (2026-08-21)  
Host: Windows 11 Professional 64-bit, build 10.0.26200  
Rust host triple: `x86_64-pc-windows-msvc`

## Toolchain

- `rustc 1.98.0 (88d9e12ae 2026-08-18)`, LLVM 22.1.8.
- `cargo 1.98.0 (797e8a9bc 2026-08-05)`.

## Mandatory gate

The following commands were executed from the workspace root:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo test --workspace` | PASS — 70 unit tests, 0 failed; all doc-tests passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |

The initial baseline before Chapter 1 closure contained 66 passing unit tests.
Four conformance tests were then added: critical-path/slack, the complete typed
MatMul–Bias–ReLU tuple, its negative port/bias cases, and its distinct
Execution IR candidate. No baseline test was deleted or weakened.

## Executed conformance examples

| Command/case | Observed result |
|---|---|
| `traces` projected residual | exact 4 structural traces; 10 ideals visited |
| `safety` projected residual | proved; 10 configurations; 1 terminal |
| `confluence` projected residual | proved by independence; 3 jointly enabled pairs |
| `params` projected residual | 3 bindings verified; manifest `7fd4adbd…d5bd` |
| `certify` fork/join | exact direct construction; 3 action/operator pairs |
| `certify` fused chain | exact weak simulation; 2 product states, 1 transition |
| `certify` operational stutter | exact weak simulation; 4 states, 4 transitions |
| `certify` tiled add | exact weak simulation; 5 states, 5 transitions |
| `safety` missing join | expected exit 1; `J` observes uninitialized `sq` |
| `safety` destructive alias | expected exit 1; `B` finds `ex_z` instead of `ex_x` |
| just-in-time live profile | exact logical peak 12 MiB |
| early-projection live profile | exact logical peak 16 MiB |
| `memory-opt` projected residual | exact sequential optimum 12 MiB; local lower bound 12 MiB; 10 DP states |
| `memory-check --capacity "12 MiB"` | feasible with a 12 MiB witness trace |

## Corrections made by the master audit

- Added precedence-only critical path and scheduling slack with positive
  abstract durations. The API explicitly excludes machine-time prediction.
- Added the textbook projected-residual timing witness: critical path 12 and
  slack 7 for `Cs` at target 12.
- Added Figure 1.1 / Example 1.6 with typed `matmul` and `bias_add` rules,
  ordered-port rejection, bias-shape rejection, and a distinct execution.
- Centralized mathematical status and evidence provenance vocabulary in
  `ritl-analysis`; `ritl-proof` re-exports the shared types.
- Changed the Chapter 2 local payload result to the public type
  `LowerBound<Bytes, LocalBoundWitness>` with `DerivedProof` provenance.
- Added book references to the principal public mathematical objects and
  algorithms, plus the repository-wide `BOOK_TRACEABILITY.md` matrix.

## Audited gaps against revision 1.8

- A general timed-schedule IR is intentionally absent. Only the exact
  precedence-only Chapter 1 calculation is implemented.
- Chapter 2.1 logical materialization is implemented; reservation, workspace,
  fixed-address allocation, and legal reuse (M2B) are not implemented.
- Chapter 2.2 movement/hierarchy and Chapters 3–5 are not implemented.
- Chapter 6's formal demand-record definition is missing from revision 1.8;
  no normative API has been invented.
- Public syntax/HIR plumbing types still need broader rustdoc coverage, but
  the public APIs representing current textbook notions now carry direct book
  references and are indexed in `BOOK_TRACEABILITY.md`.

No later milestone is represented as validated by this baseline.
