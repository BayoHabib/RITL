# Milestone 6F - validation record

Date: 2026-08-24  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Section 6.8 of *A Resource Theory of Inference*, revision 1.9, was extracted
from physical PDF pages 169-171 (printed pages 163-165). All three pages were
rendered to PNG and visually inspected. Equations 6.68-6.85 and Proposition
6.21 were legible and complete. No clipped, overlapping, missing, or unreadable
normative content was observed.

The implementation preserves these boundaries:

- embedding counts require a frozen index realization;
- equal numerical rows remain distinct addresses;
- access multiplicity is not a cache-miss count;
- convolution input reuse is an exact fiber, not a uniform heuristic;
- indexed view and materialized im2col are different candidates;
- a fixed expert relation is not a physical network route;
- expert-packed event count does not complete the packing record;
- no specialization contains a physical store, service rate, or elapsed time.

## Mandatory gate

Executed from the Rust workspace root after the final test update:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace executed 204 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 60 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 204 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` with size 1,948,672 bytes.

## Milestone-specific tests

Nine new tests validate:

- frozen embedding repetition multiplicities and both candidate ledgers;
- rejection of empty and out-of-range embedding realizations;
- exact convolution work, weight geometry, view, and im2col ledgers;
- stride/dilation-aware input fibers including edge and center effects;
- convolution extent, fiber-resource-limit, and overflow failures;
- fixed-route degrees, loads, work, accesses, payloads, and events;
- exact expert-packed event projection with an open full-record obligation;
- routing degree limits, duplicate edges, and out-of-range edges;
- the empty routing relation without arithmetic underflow.

The 195 pre-M6F tests continue to pass.

## Release CLI conformance

All commands in `examples/controlled_specialization_commands.txt` passed
against the release binary.

The embedding fixture reported `20` references, `12` distinct elements, and
three unique rows. Direct gather used `40 B/5 events`; retain-all used
`24 B/3 events` and 24 raw retained bytes.

The dilated convolution fixture reported `72` multiplications, `54` additions,
72 weight/input references, 25 referenced input positions, a center spatial
multiplicity of eight, and im2col demand `144 B/2 events/72 B raw` versus zero
at the indexed-view lowering boundary.

The routing fixture reported route degrees `[2,1,0,1]`, expert loads
`[1,3,0]`, work `(24 mul,15 add)`, dispatch/return payloads `(16 B,48 B)`, and
eight tokenwise events. The expert-packed projection was four events while its
full record remained explicitly `OPEN`; topology and elapsed-time claims were
both false.

## Scope conclusion

Milestone 6F completes the planned Chapter 6 controlled specialization layer.
Cache behavior, physical padding, network topology, allocation rounding,
machine binding, and time prediction remain outside these records. Typed
Chapter 5 machine binding is the next implementation boundary.
