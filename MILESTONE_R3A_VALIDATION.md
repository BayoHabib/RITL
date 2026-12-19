# Research Milestone R3A validation record

Implemented scope:

- content-addressed `ritl.strategy.choice-space/1` records;
- exact source-Dataflow binding;
- deterministic exhaustive fusion triples over distinct ordered actions;
- deterministic requested add-tiling choices;
- deterministic transpose-layout choices;
- checked finite choice-count arithmetic;
- explicit caller-supplied choice limit before allocation;
- canonical R2 transactions for proposal-applicable entries;
- exact typed `RewriteTransactionError` retention for rejected entries;
- explicit `transaction-proposal` applicability scope;
- recursive admitted-transaction audit;
- full decision and choice-space reconstruction during audit;
- rejection of duplicate tile counts, excessive spaces, stale sources,
  tampered decisions, and stale identities;
- `ritl strategy-space` CLI surface.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-space examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --name r3a_layout_space
```

Fixture result:

```text
schema:                    ritl.strategy.choice-space/1
id:                        ee12b64c5324c3ea4285c8026f2fc410aeac5fc3bf42435e2106219ca5a74c43
source dataflow:           a2e62794862275ef95c34bdd6d036ad81ec3b2aa1275120f753e2bc042fe15d4
applicability scope:       transaction-proposal
actions:                   2
containers:                4
requested tile counts:     2, 3
fusion choices:            8
tiling choices:            4
layout choices:            4
total choices:            16
proposal-applicable:       4
rejected with evidence:   12
choice limit:            1000
audit status:              canonical
```

The four admitted proposals are one structurally valid fusion transaction,
two tilings of the first add action, and one layout of the materialized
intermediate. Proposal admission is not full strategy admission. Milestone
R3B subsequently applies each selected rule, rebuilds its semantic/resource
evidence, and retains those second-gate failures before ranking begins.
