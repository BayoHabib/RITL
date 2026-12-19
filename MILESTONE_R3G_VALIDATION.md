# Research Milestone R3G validation record

Implemented scope:

- content-addressed `ritl.strategy.heuristic-policy/1` records;
- content-addressed `ritl.strategy.heuristic-proposal/1` records;
- content-addressed `ritl.strategy.heuristic-space/1` records;
- declared objective label, unit, direction, selection budget, engine, and
  external SHA-256 evidence commitment;
- fixed `evaluation-order-only` claim scope and `Assumption` provenance;
- finite partial proposals over exact eligible R3F step identities;
- rejection of duplicate, unknown, and ineligible step estimates;
- deterministic priority ordering and budget application;
- positional retention of every R3F entry as selected, budget-deferred,
  unproposed, or inherited-ineligible;
- preservation of exact R3E status and dominators plus independent R3F ranks;
- full R3A -> R3B -> R3C -> R3D -> R3E -> R3F -> R3G reconstruction during
  audit;
- detection of tampered selection orders and spaces;
- `ritl strategy-heuristic-search` CLI surface;
- no heuristic optimality, proof, measurement, or physical-performance claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-heuristic-search examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --io-max-states 1000000 --io-max-orders 1000000 --model-weights 1,1,1,1 --model-unit logical-score-unit --heuristic-objective external-priority --heuristic-unit priority-unit --heuristic-direction min --heuristic-limit 2 --heuristic-engine synthetic-engine/1 --heuristic-evidence 2222222222222222222222222222222222222222222222222222222222222222 --heuristic-scores 8:20,9:10,14:30 --name r3g_layout_search
```

Fixture result:

```text
schema:             ritl.strategy.heuristic-space/1
id:                 7d9450a89d6408321a9c2c1e67355e19bb45c1941f5b1557915033b10704cf68
entries:            16
selected:            2
deferred:            1
claim scope:        evaluation-order-only
heuristic evidence: assumption
optimality claim:   none
```

Discriminating schedule:

```text
TileAdd(3)       R3E Dominated  heuristic estimate 10  selected rank 1
TileAdd(2)       R3E Dominated  heuristic estimate 20  selected rank 2
TransposeLayout  R3E Frontier   heuristic estimate 30  deferred by budget
```

The fixture intentionally schedules both dominated alternatives ahead of the
exact frontier point. Audit accepts the schedule as a valid external proposal
while preserving the contrary exact dominance evidence. Reversing the stored
selection order is rejected as a stale R3G space.
