# Milestone 7B validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definition 7.12, Proposition 7.13, Theorem 7.14, Proposition 7.15,
Table 7.1, and Example 7.16.

Implemented scope:

- exact finite binary value geometry;
- finite round-to-nearest with a deterministic tie rule;
- domain-qualified normal, underflow, and mixed error laws;
- explicit exceptional policies and non-real outcomes;
- reachable-result proof gate for primitive laws.

No host floating-point arithmetic is used for certified values or bounds.
Large finite sets are not sampled: exact enumeration either completes under an
explicit limit or returns `EnumerationLimit`.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- floating-format --precision 3 --emin -2 --emax 2
```

The dedicated tests reproduce `u=1/8`, `alpha=1/16`, `nu=1/4`, `Omega=7`,
the three positive subnormals, `RN(17/32)=1/2`, the `1/40` underflow case,
the smallest-subnormal product, FTZ relative error one, overflow to infinity,
invalid-to-NaN, and Proposition 7.15's global-relative counterexamples.
