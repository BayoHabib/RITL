# Milestone 7E validation record

Normative source: *A Resource Theory of Inference*, revision 2.6,
Definitions 7.31, 7.32, and 7.38, Theorems 7.33 and 7.35,
Corollary 7.36, Propositions 7.39 and 7.40, and Examples 7.34 and 7.37.

Implemented scope:

- exact finite condition-modulus enumeration and general proof-carrying
  modulus certificates;
- separate forward defect and finite/infinite backward-error radius;
- condition-mediated backward-to-forward conversion;
- forward and backward forms of the observation propagation theorem;
- explicit reachable-set image, tube-inclusion, and norm compatibility gates;
- componentwise linear envelopes that retain block-quantization information;
- general observation-boundary assessment and exact top-one margin radii.

All numerical calculations use exact rational arithmetic. The implementation
does not identify backward stability with small forward error. A constant
proved on `D`, `q(D)`, `R`, or `T` cannot be substituted for another without
matching identities and nonzero proof artifacts. Failure of the strict
boundary-margin inequality is `Open`, not rejection and not a proved label
change.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- observation-bound --representation 1/10 --condition 3 --algorithm 1/20 --observer-lipschitz 2 --observer-realization 1/100
cargo run -q -p ritl-cli -- numerical-admission-status
```

Dedicated conformance checks include:

- finite condition modulus `max ||F(u)-F(v)||/||u-v||` with maximizing pairs;
- Example 7.34: condition `100` times backward radius `1/10` gives forward
  bound `10`;
- explicit rejection of an infinite backward radius in Theorem 7.33;
- forward observation bound `71/100` and backward form `81/100` for the exact
  test dossier;
- rejection of incompatible output tubes and missing reachability proofs;
- Example 7.37: componentwise state envelope `1/3`, observed bound `11/30`,
  versus coarse bound `17/30` after the same algorithmic term;
- exact top-one radius `1/2` for logits `(3,1,2)`;
- preservation at error `49/100` but `Open` at equality `1/2` for unit margin.
