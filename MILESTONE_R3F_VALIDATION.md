# Research Milestone R3F validation record

Implemented scope:

- content-addressed `ritl.strategy.ranking-policy/1` records;
- content-addressed `ritl.strategy.empirical-catalog/1` records;
- content-addressed `ritl.strategy.ranking-space/1` records;
- checked weighted model scoring over exactly the four R3E coordinates;
- explicit `Assumption` provenance for model scores;
- optional complete empirical point coverage with unit, nonzero sample count,
  external evidence commitment, and `Measurement` provenance;
- deterministic tie-aware model and empirical ranks stored independently;
- positional retention of all R3E ineligible, frontier, and dominated entries;
- immutable preservation of exact Pareto statuses and dominator witnesses;
- full R3A -> R3B -> R3C -> R3D -> R3E -> R3F reconstruction during audit;
- rejection of arithmetic overflow, incomplete or extraneous empirical data,
  duplicate steps, zero commitments, and tampered ranks;
- `ritl strategy-ranking-analysis` CLI surface;
- no claim that a weighted logical score is latency, energy, physical traffic,
  measured performance, or global optimality.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-ranking-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --io-max-states 1000000 --io-max-orders 1000000 --model-weights 1,1,1,1 --model-unit logical-score-unit --name r3f_layout_ranking
```

Primary fixture result:

```text
schema:                    ritl.strategy.ranking-space/1
id:                        0ccca9606095fa9d90391093160fd1088d7cc0110c7ecbc21d9dc181060da975
entries:                   16
ranked points:              3
ineligible:                13
proven dominance source:   R3E/derived-proof
model ranking source:      assumption
empirical ranking source:  absent
```

Model points for weights `[1,1,1,1]`:

```text
TransposeLayout  R3E Frontier   model score 341  rank 1
TileAdd(2)       R3E Dominated  model score 635  rank 2
TileAdd(3)       R3E Dominated  model score 831  rank 3
```

The model score is exact only as arithmetic under its declared weighting
assumption. It is not an exact physical cost. A synthetic negative fixture
assigns an empirical order different from the model order and verifies that
the R3E frontier and all exact dominator witnesses remain unchanged.
