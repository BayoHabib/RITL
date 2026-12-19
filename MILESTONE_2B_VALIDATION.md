# Milestone 2B — validation record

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

Result: all commands passed. The workspace test run executed 76 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-materialization` | 20 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| Total | 76 |

The CLI and diagnostics crates contain no unit tests. All crate doctest targets
also passed with no doctest cases.

## Milestone-specific checks

Six new `ritl-materialization::reservation` tests passed:

- projected-residual early/late schedules preserve makespan 12 and produce
  exact timed logical peaks of 16/12 MiB;
- completion-time and launch-time policies produce the canonical 8/14 B gap,
  while a separate 3 B workspace produces a 17 B augmented peak without
  changing logical liveness;
- fixed-address validation rejects overlapping simultaneous placements;
- equal positive footprints close the interval-coloring lower/upper gap;
- last-use reuse succeeds only with proof-grade alias/layout evidence and is
  rejected when the input has a later consumer;
- precedence and explicit reservation-policy violations return witnesses.

## CLI conformance

The certified `examples/reservation_chain.ritl` commands were executed:

```text
reservation-profile ... --policy completion
reservation-profile ... --policy launch --workspace "B=3 B"
arena-allocate ... --policy launch --alignment "mu=2,mv=8"
```

Observed results:

| Check | Result |
|---|---:|
| Completion-time logical peak | 8 B |
| Completion-time reserved peak | 8 B |
| Launch-time reserved peak | 14 B |
| Launch-time augmented peak with workspace | 17 B |
| Aligned arena lower bound | 14 B |
| Constructed aligned arena | 16 B (`UpperBound`) |

Both projected-residual timed schedules were also executed through the CLI.
They produced 16 MiB and 12 MiB exact completion-time peaks at the same
makespan of 12 abstract time units.

## Scope conclusion

Milestone 2B is validated for the declared single-store prompt-release model.
No result in this record claims hierarchy legality, traffic optimality,
machine capacity, or latency. Those remain later milestones.
