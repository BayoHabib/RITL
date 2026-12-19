# Research Milestone R2A validation record

Source: first typed strategy step in the non-normative R2 phase of
`ROADMAP.md`.

Implemented scope:

- immutable, content-addressed `ritl.strategy.step/1` schema;
- ownership of the canonical R1D transaction, R1E candidate, and R1F resource
  record;
- exact source and output dataflow composition boundaries;
- canonical proposal/candidate/resource trace events;
- per-phase newly closed obligation sets;
- monotone final resolution for every transaction obligation;
- evidence artifacts for every closed entry;
- exact coverage and disjointness checks for final open/closed states;
- nested re-audit and canonical step reconstruction;
- mismatch and tampering rejection;
- `strategy-step` CLI inspection.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p ritl-cli -- strategy-step examples/tiny_cnn_walkthrough.ritl --plan tiny_cnn_activations --geometry declared --declaration tiny_cnn_feature_access --fuse FeatureConv:FeatureRelu:ex_features_linear --name feature_fusion
```

Tiny-CNN trace result:

```text
proposal-validated: closed 0 obligations
candidate-rebuilt:  closed 11 obligations
resources-rebuilt:  closed 5 obligations
final closed:        16 obligations
final open:          10 obligations
trace_status:        canonical-and-audited
strategy_status:     partial
```

Workspace result: 295 unit tests passed, 0 failed, plus successful doc tests.

R2A does not yet compose multiple steps, scope equal obligation kinds across
steps, build a schedule, bind a machine, generate backend code, or attach
measurements. These limits remain explicit rather than inferred from a valid
single-step trace.
