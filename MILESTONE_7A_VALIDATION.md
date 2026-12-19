# Milestone 7A validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definitions 7.6, 7.8, 7.9, Equation 7.18, and Theorem 7.10.

Implemented scope:

- complete numerical-realization structure;
- finite completeness audit;
- three-state numerical certificate;
- Chapter 6 rebuild closure and retained-coordinate equality audit;
- Example 7.11 error/budget relation (`1/6 <= 1/5`) as a conformance test.

A nonzero proof-artifact digest is a typed identity for evidence, not a proof
by itself. M7A validates dossier structure, identities, finite coverage,
status logic, and consistency with audited Chapter 6 records.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- numerical-admission-status
```

Dedicated tests cover:

- a complete six-field realization;
- a missing deterministic tie rule;
- mandatory representation-change rebuild coordinates;
- certification of `1/6` under tolerance `1/5`;
- an upper bound above tolerance remaining open;
- rejection only with an actual-error lower-bound witness above tolerance;
- a changed coordinate incorrectly declared retained.
- a dependency manifest without a coverage proof remaining open.
