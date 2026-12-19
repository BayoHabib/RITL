# Milestone 6B - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Revision 1.9 of *A Resource Theory of Inference* was compared with revision
1.8. The new PDF identifies itself as the Chapter 6 complete edition and adds
Sections 6.2-6.10, Definitions 6.2-6.5, the finite access/event/storage
calculus, concrete kernel specializations, and the Section 6.9 handoff audit.

Physical PDF pages 150-175 (printed pages 144-169) were rendered to PNG.
The chapter opening, Definitions 6.4-6.5, Figure 6.2, the access calculus,
Definition 6.11, the quantity-separation table, attention specialization, and
the Section 6.9 audit/handoff pages were visually inspected. No clipped,
overlapping, missing, or unreadable normative content was observed.

The revision 1.8 open issue is closed because revision 1.9 now supplies:

- the fixed-shape semantic kernel and implementation candidate;
- the kernel accounting contract;
- the extraction map `R6`;
- the full machine-open tuple of Equation 6.9;
- field-level proof roles and provenance;
- the candidate-wise handoff audit.

The old `KernelDemandDraft` was not silently promoted. A separate revision 1.9
record and fingerprint domain were implemented.

## Mandatory gate

Executed from the Rust workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace executed 163 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 19 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 163 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` with size 1,797,632 bytes.

## Milestone-specific tests

Eleven new tests validate:

- the complete Exercise 6.3 record at `n=8`, `omega=2`;
- deterministic prebinding record identity;
- mandatory per-action typed demands;
- explicit reserve/release allocation lifetimes;
- logical event payload from declared width and multiplicity;
- mandatory field-level certificates;
- rejection of `Interval` as a Definition 6.5 field status.
- rejection of machine-relative certificate fields in a machine-open record;
- fingerprint sensitivity to required-mode proof identity;
- padding-only event payloads;
- an explicit expansion resource limit for the finite Exercise 6.3 fixture.

The eight Milestone 6A tests continue to pass, including Table 6.1, Proposition
6.1, the historical draft boundary, and all prebinding negative claims.

## Release CLI conformance

The release binary passed:

```text
ritl affine-record --n 8 --scalar-bytes 2
ritl kernel-demand-status
ritl reduction-demand --n 16 --scalar-bytes 2
```

The affine fixture reported:

```text
18 augmented actions
17 precedence edges
8 multiply + 8 add occurrences
4 individual raw allocations, 8 bytes total
parameter boundary: 2 bytes, 1 event
data boundary: 48 bytes, 3 events
24 audited quantitative field certificates
contains machine supply: false
```

`kernel-demand-status` reports revision 1.9 and
`FormalDefinitionImplemented`. The reduction conformance output remains
unchanged and latency ordering remains explicitly `OPEN`.

## Scope conclusion

Milestone 6B closes the specification gate and produces a replayable,
candidate-relative machine-open demand record. It does not establish physical
admission, routing, service, scheduling, deadlines, or latency. Those require
the Chapter 5 configured-machine and typed-binding layers.
