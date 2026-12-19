# Milestone 4C - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

The supplied PDF of *A Resource Theory of Inference*, revision 1.8, was
extracted and physical pages 89-90 and 97-101 (printed pages 84-85 and 92-96)
were rendered and visually inspected. M4C implements Definition 4.3, Theorem
4.4, Definition 4.17, Theorem 4.18, Definitions 4.19-4.20, and Proposition
4.21. The following boundaries were preserved:

- directed discrepancy is one-sided and zero does not imply reverse equality;
- passwise error composition requires a pseudometric and produces an upper bound;
- every graph node is an admissible record plus a feasible fully specified plan;
- resource coordinates are comparable only under identical fixed declarations;
- Pareto vectors are jointly attained, never assembled from different plans;
- exact-vector pruning requires a coordinatewise nondecreasing objective;
- interval dominance compares candidate upper endpoints with target lower endpoints;
- a lower bound below a deadline does not certify feasibility;
- a finite upper endpoint comes from a constructed feasible plan;
- stochastic arrivals and percentile objectives are outside this deterministic API.

The rendered pages were removed after inspection.

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace run executed 144 unit tests:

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
| `ritl-transform` | 34 |
| Total | 144 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` (1,601,536 bytes).

## Milestone-specific tests

Nine new `ritl-transform` tests passed:

- finite directed `sup-sup-inf` discrepancy with a maximizing witness;
- pseudometric composition `1/20 + 1/10 + 1/5 = 7/20` and rejection without
  triangle-inequality evidence;
- Exercise 4.10 frontier `{A,B,C,E}` with `D` dominated only by `A`;
- rejection of partial and declaration-incomparable graph nodes;
- deterministic content-addressed graph identity;
- interval dominance requiring upper-versus-lower separation rather than lower
  bounds alone;
- Exercise 4.12 reject/certify/undecided/invalid outcomes;
- explicit undecided result for a lower bound below deadline without construction;
- rejection of a lower bound that covers only part of the declared family.

## Release CLI conformance

The four commands in `examples/transformation_graph_decision_commands.txt`
passed against the release binary:

| Command | Result |
|---|---|
| `compose-error` | composed upper bound `7/20` |
| `pareto-frontier` | frontier `A, B, C, E`; dominated `D` |
| finite `decision-sandwich` | `[10,12]`, deadline 13: certify plan; gap `6/5` |
| open `decision-sandwich` | lower 10, no construction, deadline 13: undecided |

## Scope conclusion

M4C completes the generic deterministic transformation-and-decision protocol.
It does not instantiate all machine-bound case studies, admit stochastic or
percentile objectives, or use measurements as mathematical certificates.
Following the master dependency order, the next layer is the Chapter 6
machine-open demand contract before Chapter 5 machine binding.
