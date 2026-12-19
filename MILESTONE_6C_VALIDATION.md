# Milestone 6C - validation record

Date: 2026-08-24  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Sections 6.3-6.5 of *A Resource Theory of Inference*, revision 1.9, were
extracted from physical PDF pages 156-163 (printed pages 150-157). All eight
pages were rendered to PNG. The extraction boundary, Definition 6.8,
Proposition 6.9, Definition 6.11, the quantity-separation table, Example 6.14,
Equations 6.31-6.40, Figure 6.3, Proposition 6.15, and Example 6.16 were
visually inspected. No clipped, overlapping, missing, or unreadable normative
content was observed.

The implementation preserves these boundaries:

- references are access occurrences, not traffic;
- distinct elements do not determine reload count;
- logical events are not physical transactions or startup time;
- compulsory payload is a lower bound under explicit cut hypotheses;
- exact O/G ledgers are candidate-relative;
- a crossed payload/event tradeoff does not establish latency ordering.

## Mandatory gate

Executed from the Rust workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace executed 176 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 32 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 176 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` with size 1,843,712 bytes.

## Milestone-specific tests

Thirteen new tests validate:

- Example 6.10 broadcast references, distinct counts, multiplicities, work, and payload;
- Proposition 6.9 over multiple disjoint operand slots;
- rejection of non-total and out-of-range access maps;
- Equation 6.17 typed-work aggregation;
- Proposition 6.12 payload invariance under event repartition;
- retransmission increasing payload rather than counting as repartition;
- rejection of inconsistent carried widths for one logical element;
- Example 6.14 sliding-window and separate-load ledgers;
- Equation 6.32 dense work and exact contraction access counts;
- full Example 6.16 O/G ledger conformance;
- Equation 6.40 payload-difference identity;
- explicit nondivisible-tile and overflow failures;
- equality not being mislabeled as strict Pareto dominance.

The 19 M6A-M6B kernel-demand tests continue to pass.

## Release CLI conformance

All commands in `examples/kernel_geometry_commands.txt` passed against the
release binary.

The broadcast-affine command reported `R/U` values `12/12`, `12/3`, and
`12/12`, bias multiplicity four, 12 additions, and 54 logical bytes.

The stencil command reported the book's common `12` references, `6` distinct
inputs, and `8` additions, with S=`(20 B,2 events,8 B raw)` and
L=`(32 B,8 events)`.

The contraction command reported:

```text
p=q=8, s=4
F_multiply=33,554,432
F_add=33,423,360
Braw=16,384 B
O=(3,407,872 B,576 events)
G=(3,145,728 B,736 events)
Pareto relation=Crossed
```

## Scope conclusion

Milestone 6C provides exact finite access and contraction derivators that can
feed the formal revision 1.9 record. It does not yet derive pointwise,
normalization, attention, embedding, convolution, or routing records, and it
introduces no machine binding or time prediction.
