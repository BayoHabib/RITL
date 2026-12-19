# Milestone 7F validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definition 7.41, Propositions 7.42, 7.43, and 7.45, Theorems 7.44 and 7.46,
and Equations 7.121-7.122.

Implemented scope:

- proof-carrying structural reconstruction with distinct lossless and lossy
  branches;
- exact fixed-mask and deterministic best-k tail errors;
- explicit policies for ties, non-real inputs, fewer than k nonzeros, selected
  index order, and realized-versus-maximum support accounting;
- exact softmax and attention sensitivity envelopes;
- componentwise finite-precision online-state propagation;
- strict normalizer lower-bound gate and final observation propagation.

All numerical calculations use checked exact rational arithmetic. Finite `Lp`
results expose `||e||_p^p` rather than approximating an irrational root. A
lossless codec removes only its representation-distortion term and still
requires a resource rebuild. Exact attention conditioning does not silently
bound the additional finite-precision online algorithm. Sampled-positive
normalizers do not replace a proved uniform `lambda > 0`.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- online-attention-bound --blocks 3 --row-length 4 --local-errors 1/1000,2/1000,4/1000 --sensitivity "1,0,0;1,1,0;2,0,1" --lambda 4/5 --max-value 2 --normalization-defect 1/200 --score-error 1/100 --value-error 1/200 --observer-lipschitz 3 --observer-realization 1/500
cargo run -q -p ritl-cli -- numerical-admission-status
```

Dedicated conformance checks include:

- exact reconstruction gives `eta_q=0` while retaining a mandatory rebuild;
- structural sparsity is lossless exactly when every omitted admitted
  coordinate is zero;
- fixed-mask finite-`Lp` power and `Linf` identities;
- best three-term squared error `3/2` for `(6,-4,2,-1,1/2,-1/2)`;
- softmax constant `1` and attention perturbation `1/40`;
- Exercise 7.11 terminal component envelope `(3,9,18)/1000`;
- online algorithmic defect `1/20` and observation bound `227/1000 < 23/100`;
- explicit failure when the normalizer lower-bound proof is absent.
