# Research Milestone R2O validation record

Implemented scope:

- content-addressed `ritl.strategy.r2-closure/1` audit record;
- explicit R2A-R2O milestone coverage;
- frozen manifest for 35 initial artifact roles;
- independent expected schema literals and compiled-constant comparison;
- all ten typed strategy-rule coverage entries;
- positive evidence and rejected boundary for each strategy rule;
- ten cross-milestone contract invariants;
- five negative-conformance classes;
- manifest rejection for missing, duplicate, unexpected, changed, or
  milestone-relabeled roles;
- physical-path substitution rejection;
- calibration/path link-arity rejection;
- `ritl r2-closure` CLI output;
- explicit R3, R4, measurement, and topology open boundaries.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- r2-closure
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:128:8;partition-transfer-path:ex_z:3:three-hop:48,48,128;schedule-partition-transfer;model-calibrated-partition-service-path:fixture-r2n:4db4b5f595a1681c2a79f37bae7f1661ab380d73853d368faa04a5a1f2a99ddc:32:0,1,16,1,true|0,1,8,1,true|0,1,4,1,true" --name r2o_closure_fixture
```

Closure result:

```text
schema:                          ritl.strategy.r2-closure/1
id:                              cb1afb119363054575539ce1d26cde6f0545fad35c90ba1879f7e16f4c4614fd
completed milestones:            15 (R2A through R2O)
frozen schema roles:             35
typed strategy rules covered:    10 / 10
cross-milestone invariants:      10
negative-conformance classes:     5
initial schemas frozen:          true
ready for R3:                    true
status:                          implementation contract audit
```

Negative fixtures:

```text
missing schema role:             rejected
duplicate schema role:           rejected
unexpected schema role:          rejected
changed schema version:          rejected
physical-path substitution:      rejected
two-law calibration / 3 links:   rejected
pipeline boundary discontinuity: rejected by existing R2B tests
artifact identity tampering:     rejected by recursive audit tests
```

“Frozen” means that an incompatible change to one of these initial roles
requires a new schema version. It does not prevent additive, versioned future
rules. The record is an implementation-contract audit, not a proof of hardware
performance or search optimality. R3A is the next phase.
