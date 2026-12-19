# Milestone 3A - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Result: all commands passed. The workspace test run executed 89 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 8 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| Total | 89 |

The CLI and diagnostics crates contain no unit tests. All crate doctest targets
also passed with no doctest cases. A release build completed successfully.

## Milestone-specific checks

Eight `ritl-io` tests passed:

- a weighted chain reaches its 7 B compulsory optimum, its witness replays,
  its certificate is deterministic, and a changed materialization invalidates it;
- the 10 B atomic threshold is exact and 9 B is certified infeasible;
- recomputation is a distinct graph and strictly improves one case from 10 B
  to 2 B by executing the producer twice;
- a configured state limit returns `I4001` rather than a guessed optimum;
- compulsory traffic counts used sources and produced observations only;
- shortest paths are deterministic;
- malformed public graph data is rejected before search;
- the Chapter 3.1 projected residual case attains exactly 12 MiB at 16 MiB.

## Textbook residual CLI conformance

Executed:

```text
ritl io-opt examples/io_residual_exact.ritl --plan io_residual_values --capacity "16 MiB" --model no-recomputation
```

Result:

| Check | Result |
|---|---:|
| Canonical initial backing set | `{mq}` |
| Required terminal backing set | `{my}` |
| Atomic threshold | 16 MiB |
| Compulsory lower bound | 12 MiB |
| Exact optimum | 12 MiB |
| Load/store split | 8 MiB / 4 MiB |
| Reachable states | 1,066 |
| Legal edges | 4,066 |

The shortest witness computes the main branch first, drops dead predecessors,
loads `mq` just in time, computes the join and final action, and stores `my`.
The CLI emitted I/O certificate
`622a95be02416fc120153e2e380387644e512c975a8e7a7b1d6d206e79fc62bc`.

At 15 MiB the same command reports an infinite optimum with the exact reason
that usable capacity is below the 16 MiB nondestructive atomic threshold.

## Scope conclusion

Milestone 3A is validated for finite complete-object two-level games under the
explicit canonical source/observation boundary. State enumeration is
exponential and guarded by a caller-provided limit. The result does not model
cache lines, streaming, in-place overwrite, packetization, hierarchy timing,
or analytical partition/GEMM bounds. Those require different games or M3B.
