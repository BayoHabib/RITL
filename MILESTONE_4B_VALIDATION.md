# Milestone 4B - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

The supplied PDF of *A Resource Theory of Inference*, revision 1.8, was
extracted and physical pages 91-97 (printed pages 86-92) were rendered and
visually inspected. The implementation follows Theorem 4.5 through Theorem
4.15 and Equation 4.1.20. In particular:

- fusion requires a cover relation and exact transition composition;
- fusion does not imply a monotone memory or time improvement;
- finite tiling exactness is limited to the declared admitted domain;
- binary32 reduction tiling needs preserved order, an explicit reassociation
  contract, or positive tolerance;
- rematerialization requires pure deterministic recomputation with the same
  inputs and no hidden effects;
- layout conversion updates the complete semantic boundary by a checked
  bijection and inverse;
- numerical propagation is an upper bound over domains covering both reachable
  executions, not predicted error.

The temporary rendered pages were removed after visual inspection.

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace run executed 135 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 25 |
| Total | 135 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` (1,506,304 bytes).

## Milestone-specific tests

Twelve new `ritl-transform` tests passed:

- exact cover fusion and explicit non-cover rejection;
- exact fusion operation/payload/message ledger reconstruction;
- Counterexample 4.7 with an 8-byte feasible source and 16-byte fused peak;
- exact finite tiling reconstruction over every admitted case;
- binary32 reduction reassociation that cannot be silently called exact;
- stencil tile, payload, message, launch, footprint, and service identities;
- rematerialization purity rejection and both traffic-removal variants;
- strict serial rematerialization break-even classification;
- layout non-injection and forgotten-consumer rejection;
- row-padding and packed-quantization footprint identities;
- Example 4.16's exact `21/200 = 0.105` propagated upper bound against a
  `1/10` budget;
- rejection when reachable-domain coverage is not proved.

## Release CLI conformance

All four commands in `examples/transformation_checker_commands.txt` passed
against the release binary. They reproduced:

| Command | Key result | Logical role |
|---|---|---|
| `fusion-capacity` | unfused 8 B feasible; fused 16 B infeasible | Exact ledger/counterexample |
| `stencil-tiling` | 3 tiles, 92 B, 6 messages, 3 launches, 36 B footprint | Exact declared-plan ledger |
| `row-padding` | 32 B stride, 96 B footprint, 36 B padding | Exact footprint ledger |
| `error-budget` | bound `21/200` above budget `1/10` | Insufficient upper-bound certificate, not observed violation |

## Scope conclusion

M4B validates individual fusion, tiling, rematerialization, layout/packing, and
numerical-error transformations under their explicit hypotheses. It does not
compose them into a transformation graph, compute Pareto frontiers, or issue
M4C decision-sandwich conclusions.
