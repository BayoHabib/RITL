# Milestone 4A - validation record

Date: 2026-08-23  
Platform: Windows, MSVC Rust toolchain  
Compiler: `rustc 1.98.0 (88d9e12ae 2026-08-18)`  
Cargo: `cargo 1.98.0 (797e8a9bc 2026-08-05)`

## Normative-source audit

The supplied PDF of *A Resource Theory of Inference*, revision 1.8, was
extracted and pages 83-86 were rendered and visually inspected. M4A implements
only Definition 4.1, Equation 4.1.1, Definition 4.2's generic certificate
envelope, Figure 4.1's rebuild rule, and Table 4.1. The following boundaries
were preserved:

- a record aggregates execution and resource declarations without identifying
  them with each other;
- machine-open requirements contain no numerical makespan or exact timed plan;
- the exact constructed-plan vector is distinct from a lower-bound vector;
- proof status and evidence provenance remain independent;
- a transformed resource ledger is rebuilt and never automatically copied;
- concrete fusion, tiling, rematerialization, layout, and numerical proofs are
  not claimed by M4A.

## Mandatory gate

Executed from the workspace root:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
```

All commands passed. The workspace run executed 123 unit tests:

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
| `ritl-transform` | 13 |
| Total | 123 |

The CLI and diagnostics crates contain no unit tests. All doctest targets also
passed with no doctest cases. The optimized Windows binary was rebuilt at
`target/release/ritl.exe` (1,485,312 bytes).

## Milestone-specific tests

Thirteen `ritl-transform` tests passed:

- a machine-bound dossier is resource complete for the full exact-plan claim;
- explicitly unmodeled movement does not satisfy a link-resource claim;
- a machine-open record rejects numerical makespan;
- changing materialization invalidates declaration-bound proof/resource entries;
- exact plan ledgers require machine binding and identical payload/message link axes;
- empirical measurement provenance remains distinct from theorem status;
- structural transformations must rebuild every Table 4.1 field, including workspace;
- multiple transformation classes use the union of rebuild obligations;
- open preconditions and unproved transformed safety cannot produce a certificate;
- an error upper bound above the tolerance budget cannot certify admissibility;
- affected resource coordinates cannot reuse a source derivation artifact;
- an exact transformed plan requires a fresh plan derivation;
- a valid fully rebuilt transformation produces a stable content-addressed
  certificate distinct from its source record.

## Release CLI conformance

The three commands in `examples/transformation_rebuild_commands.txt` passed
against the release binary:

| Classes | Required rebuilt fields |
|---|---|
| scheduling | dependencies, span, overlap, peak residence, makespan |
| structural + storage | actions, materializations, work, traffic, messages, workspace, footprint, critical path |
| placement/layout + numerical | placement, per-store peak, per-link payload, transaction granularity, representation size, operation mix, rates, tolerance |

Every output states that transformed resource claims require fresh derivation
artifacts.

## Scope conclusion

M4A validates the completeness, identity, proof wiring, and reconstruction
manifest of supplied implementation records. A valid generic transformation
certificate is conditional on its referenced semantic proof artifacts. M4A
does not independently prove transformation-specific semantics. Those positive
checkers, including the canonical fusion-capacity and floating-reduction
counterexamples, are the next milestone M4B.
