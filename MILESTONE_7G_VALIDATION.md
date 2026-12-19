# Milestone 7G validation record

Normative source: *A Resource Theory of Inference*, revision 2.6, Section 7.8
and Exercises 7.1-7.11.

Implemented scope:

- exact nearest-level uniform errors for finite scalar codecs;
- an exact factorized polynomial witness showing why finite benchmark success
  does not establish a uniform-domain bound;
- empirical finite-benchmark mean and maximum audits with a separate
  uniform-domain proof status;
- independent three-state classification for exact and upper-bound evidence;
- executable dossiers covering every Section 7.8 exercise through the APIs
  introduced in Milestones 7A-7F;
- a public closure inventory and the `chapter7-closure` CLI command.

The closure inventory is non-normative. Test coverage does not prove general
real-domain suprema, machine-relative legality or performance, or stateful and
dynamic candidates. Those remain explicit proof-artifact, Chapter 5, and
Chapter 8-and-later boundaries respectively.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- chapter7-closure
cargo run -q -p ritl-cli -- numerical-admission-status
```

Result: all four workspace validation commands pass; `cargo test --workspace`
runs 269 unit tests with 269 passed, 0 failed, plus successful doc tests.

Dedicated conformance checks include:

- Exercises 7.1-7.4: equal-width codec errors, finite benchmark scope,
  metadata footprints, and Certified/Rejected/Open classification;
- Exercises 7.5-7.8: finite binary geometry and exceptions, reduction-tree
  coefficients, mixed precision, and aligned quantized footprints;
- Exercises 7.9-7.11: conditioning and top-one robustness, exact pruning, and
  the componentwise finite-precision online-attention dossier;
- a regression check that an exactly representable odd-index binary value is
  returned directly before applying a tie rule;
- a closure audit requiring the ordered set of all eleven exercises while
  preserving the external open boundaries.
