# Milestone 6D - validation record

Date: 2026-08-24  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

Sections 6.6-6.6.2 of *A Resource Theory of Inference*, revision 1.9, were
extracted from physical PDF pages 163-165 (printed pages 157-159). All three
pages were rendered to PNG and visually inspected. Equations 6.41-6.47, the
layer-normalization candidate table, Proposition 6.17, and the negative
composition limitations were legible and complete. No clipped, overlapping,
missing, or unreadable normative content was observed.

The implementation preserves these boundaries:

- primitive dependency depth is not elapsed time;
- balanced reassociation needs explicit numerical-contract permission;
- references and declared crossings are not physical traffic;
- layer-normalization scalar-statistics storage remains open;
- fusion requires semantic and numerical certificates;
- fused raw peak and chain demands must be rebuilt, not inferred from aggregates.

## Mandatory gate

Executed from the Rust workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace executed 187 unit tests:

| Crate | Passed |
|---|---:|
| `ritl-analysis` | 7 |
| `ritl-bounds` | 13 |
| `ritl-execution` | 8 |
| `ritl-hash` | 3 |
| `ritl-hir` | 7 |
| `ritl-io` | 16 |
| `ritl-kernel-demand` | 43 |
| `ritl-materialization` | 25 |
| `ritl-params` | 2 |
| `ritl-proof` | 17 |
| `ritl-semantics` | 5 |
| `ritl-syntax` | 7 |
| `ritl-transform` | 34 |
| Total | 187 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` with size 1,882,112 bytes.

## Milestone-specific tests

Eleven new tests validate:

- Equation 6.41 scaling of every typed primitive coordinate;
- identical row-reduction work with left-fold and balanced-tree depths;
- rejection of balanced reassociation without numerical permission;
- Equation 6.45 layer-normalization work counts;
- exact input access counts and Lrow/Lstream residence ledgers;
- the singleton-width reduction edge case;
- Equations 6.46-6.47 work and directed-payload composition;
- explicit open fused peak and chain-demand results;
- mandatory numerical-order certification;
- rejection when the intermediate exceeds either directed payload;
- explicit checked-arithmetic overflow.

The 176 pre-M6D tests continue to pass.

## Release CLI conformance

All commands in `examples/kernel_composition_commands.txt` passed against the
release binary.

The pointwise command reported `8 * 3 = 24` multiply occurrences. The balanced
row reduction reported 14 applications and depth 3 for `R=2,D=8`, while making
no elapsed-time claim. The `R=2,D=4,omega=2` normalization command reported:

```text
F_add=22, F_sub=16, F_mul=28, F_rsqrt=2
X references=24, distinct=8
Lrow=(16 B,2 events,8 B retained row)
Lstream=(48 B,6 events,no retained row)
```

The composition command added work `10+6=16`, transformed directed payloads
from `(100 B,80 B)` to `(80 B,60 B)`, and reported `40 B` eliminated in
aggregate. Raw peak and chain-demand outputs remained explicitly `OPEN`.

## Scope conclusion

Milestone 6D provides exact pointwise, reduction, normalization, and
composition derivators for formal revision 1.9 records. Attention, embedding,
convolution, fixed routing, machine binding, and time prediction remain open.
