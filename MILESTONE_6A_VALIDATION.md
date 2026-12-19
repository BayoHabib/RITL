# Milestone 6A - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

The supplied PDF of *A Resource Theory of Inference*, revision 1.8, was
extracted and physical pages 149-152 (printed pages 144-147) were rendered and
visually inspected. The implemented normative surface is limited to the
Chapter 6 contract, Section 6.1, Table 6.1, Proposition 6.1, and Exercises
6.1-6.2.

The final paragraph of Section 6.1 promises that Section 6.2 will define the
typed demand record and accounting contract. In revision 1.8, Section 6.2
contains only exercises. This is recorded as
`RITL-OPEN-CH6-DEMAND-RECORD` in `OPEN_SPEC_ISSUE.md`. The provisional
`KernelDemandDraft` was not promoted to a normative complete record.

The following Chapter 6 boundaries were preserved:

- parameter count, typed work, primitive depth, raw storage, abstract payload,
  and event count remain separate coordinates;
- primitive depth is not elapsed time;
- raw storage is measured before physical allocation rounding;
- abstract-boundary payload is not universal physical-link traffic;
- equal arithmetic intensity does not order latency;
- no physical capacity, rate, startup law, achieved overlap, cache measurement,
  deadline, or latency prediction enters the machine-open crate.

The temporary rendered pages were removed after inspection.

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace run executed 152 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 8 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 152 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` (1,625,600 bytes).

## Milestone-specific tests

Eight `ritl-kernel-demand` tests passed:

- exact Table 6.1 coordinates for all three candidates at `n=16`, `omega=2`;
- C/R witness that `(P,F,QB,NB)` leaves raw storage and depth undetermined;
- lookup/dense witness that equal parameter count leaves work and touched
  parameter payload undetermined;
- exact equal intensity for C/R with latency ordering remaining `Open`;
- no complete-vector dominance pair in Exercise 6.1;
- structurally reconciled draft retaining mandatory `SpecMissing` status;
- rejection of mismatched operation and event ledgers;
- all four prebinding claims rejected with their strongest valid machine-open
  replacement statements.

## Release CLI conformance

All six commands in `examples/kernel_demand_commands.txt` passed against the
release binary:

- `reduction-demand` produced C=`(0,15,15,4,34,2)`,
  R=`(0,15,4,32,34,2)`, and M=`(0,15,4,6,90,8)` in declared units;
- C and R both reported `15/34 op/B`, while latency remained `OPEN`;
- the four prebinding audits rejected universal physical traffic, universal
  store fit, elapsed span, and equal-intensity latency;
- `kernel-demand-status` reported `SpecMissingFormalDefinition` and the open
  issue identifier.

## Scope conclusion

Milestone 6A validates the exact opening-edition geometry and negative theorem
without inventing the absent final record. Chapter 5 binding can next consume
the supported machine-open coordinates, but it must not treat the provisional
draft as a complete normative Chapter 6 certificate.
