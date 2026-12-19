# Milestone 2C — validation record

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

Result: all commands passed. The workspace test run executed 81 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| Total | 81 |

The CLI and diagnostics crates contain no unit tests. All crate doctest targets
also passed with no doctest cases.

## Milestone-specific checks

Five new hierarchy tests passed:

- a complete-object `H -> G` copy is locally legal and yields a reconstructed
  no-teleportation route;
- destination reservation at copy launch is not mistaken for valid content,
  and a consumer starting before completion is rejected;
- aggregate capacity can pass while one store overflows after baseline and
  workspace are included;
- omitting the remote copy produces a local-access witness rather than an
  implicit placement;
- store-cut hypotheses and affine duration equations are mandatory rather
  than inferred.

The positive test also checks replica-count conservation at a simultaneous
source release/destination birth, exact 6 B link traffic, a matching 6 B cut
lower bound, exact rational transfer duration 3, store-and-forward validity
bound 5, augmented timing lower bound 5 for its partial precedence declaration,
and the isolated zero-penalty transfer identity.

## CLI conformance

The certified `hierarchy-check` command was executed on
`examples/reservation_chain.ritl` with `A` in `H`, `B` in `G`, and an explicit
`X_mu` copy on `[2,5)`.

Positive result:

| Check | Result |
|---|---:|
| Local residence legality | Proved |
| Reconstructed route | `H -> G` via `X_mu` |
| Host store peak | 6 B |
| Device store peak | 14 B |
| Declared `H -> G` payload | 6 B |
| Store-cut lower bound | 6 B |
| Affine transfer duration | 3 abstract units |
| Augmented critical-path lower bound | 8 abstract units |
| Makespan | 8 abstract units |

The CLI printed the downstream hierarchy-plan fingerprint
`a46b755abc5ec993a4b1c2f0b8eb693a49113155ee80d613b484c58d54f45c2a`.
The unit test verifies deterministic reproduction and sensitivity to a changed
store baseline.

Negative capacity result with host baseline 8 B, device workspace 3 B, and
capacities `(20 B, 13 B)`:

```text
aggregate peak = 25 B <= aggregate capacity = 33 B
G peak = 17 B > G capacity = 13 B
local overflow witness = 4 B at t=5
```

The command returned exit code 1 as required for this locally infeasible plan.

## Scope conclusion

Milestone 2C is validated for finite execute-once graphs with explicit
complete-object store-and-forward copies. The affine law remains a declared
model approximation. This record does not claim cache/coherence behavior,
streaming, global I/O optimality, stochastic congestion, or measured latency.
