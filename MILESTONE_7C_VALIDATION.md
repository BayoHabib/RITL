# Milestone 7C validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definition 7.17, Lemma 7.18, Theorem 7.19, Examples 7.20 and 7.23,
Proposition 7.21, and Theorem 7.22.

Implemented scope:

- exact homogeneous and heterogeneous perturbation coefficients;
- content-addressed binary reduction trees and depth-qualified bounds;
- separate multiply-add versus fused multiply-add;
- mixed-precision product-then-reduction-tree certificates.

Every certified coefficient uses exact rational arithmetic. Reduction height
is derived from the submitted tree. The mixed certificate requires proof
identities for normal-or-zero domains, exact product embedding, the sum of
absolute products, and the reference result. No stochastic cancellation or
independence is assumed.

Reduction trees use a validated arena rather than recursive ownership, so a
long sequential chain does not make host call-stack size part of the model.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- reduction-gamma --terms 1024 --unit-roundoff 1/2048 --tree sequential
cargo run -q -p ritl-cli -- reduction-gamma --terms 1024 --unit-roundoff 1/2048 --tree balanced
```

Dedicated conformance checks include:

- `gamma_1023(2^-11) = 1023/1025` and `gamma_10(2^-11) = 10/2038`;
- equal operation counts but heights 1023 and 10;
- the order-dependent `0` versus `1/8` toy reduction;
- the `0` separate result versus exact `1/4` FMA result;
- Example 7.23's `gamma`, `epsilon_mix`, absolute, and relative envelopes;
- explicit failure when `ku >= 1` or required proof artifacts are absent.
