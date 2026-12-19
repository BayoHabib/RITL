# Milestone 6E - validation record

Date: 2026-08-24  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Section 6.7 of *A Resource Theory of Inference*, revision 1.9, was extracted
from physical PDF pages 165-168 (printed pages 159-162). All four pages were
rendered to PNG and visually inspected. Equations 6.48-6.67, Propositions
6.18-6.19, Figure 6.4, both candidate tables, and Example 6.20 were legible and
complete. No clipped, overlapping, missing, or unreadable normative content
was observed.

The implementation preserves these boundaries:

- attention is a composition of existing resource laws;
- reciprocal-multiply and scalar division are distinct primitives;
- references, boundary payload, events, and per-store raw peaks are separate;
- every byte count retains its boundary identity;
- local primitive depth is not elapsed time;
- online attention requires a nonempty complete block partition;
- Proposition 6.19 is exact-real only, not a finite-precision certificate;
- no candidate contains machine capacities, rates, topology, or latency.

## Mandatory gate

Executed from the Rust workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace executed 195 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 51 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 195 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` with size 1,899,008 bytes.

## Milestone-specific tests

Eight new tests validate:

- exact Proposition 6.18 work and Q/K/P/V access identities;
- strict separation of external and score/probability boundaries;
- exact Amat/Arow payload, event, and per-store raw-peak ledgers;
- Equations 6.57-6.58 local primitive chain demand without elapsed time;
- Equations 6.63-6.66 online block work, events, payload, and raw peak;
- Proposition 6.19 positivity with no finite-precision equivalence claim;
- rejection of incomplete/zero block partitions and missing artifacts;
- Example 6.20 conformance, zero-dimension rejection, and checked overflow.

The 187 pre-M6E tests continue to pass.

## Release CLI conformance

Both commands in `examples/attention_commands.txt` passed against the release
binary.

For Example 6.20, `attention-demand` reported:

```text
Ar=65,536, As=134,217,728
Amat external=(64 MiB,4 events)
Amat S/P=(1 GiB,262,144 events,512 MiB intermediate raw)
Arow external=64.03125 GiB in 262,144 events
Arow compute raw=4,612 bytes
local primitive depth=6,275, elapsed-time claim=false
```

For the small two-block online case, `attention-online` reported exact work
`(mul=366, add=222, sub=30, max=18, exp=30, recip=6)`, external demand
`660 B/36 events`, zero intermediate crossing, a 32-byte compute-side raw
peak, positive real-arithmetic normalizer, and no finite-precision equivalence
claim.

## Scope conclusion

Milestone 6E provides fixed-shape materialized, row-streaming, and blocked
online attention ledgers. Controlled embedding, convolution, fixed routing,
finite-precision certification, machine binding, and time prediction remain
open.
