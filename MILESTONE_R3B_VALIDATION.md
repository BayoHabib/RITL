# Research Milestone R3B validation record

Implemented scope:

- content-addressed `ritl.strategy.candidate-space/1` records;
- exact R3A choice-space, Execution, Materialization, Dataflow, and Semantic
  target binding;
- positional preservation of every R3A choice;
- unchanged preservation of proposal-level rejections;
- registered R2 application for fusion, add tiling, and transpose layout;
- machine-open resource reconstruction under explicit finite limits;
- typed R2 strategy-step composition;
- complete admitted `StrategyStep` retention;
- typed application/resource/composition failure stages;
- full two-gate independent reconstruction during audit;
- rejection of source-identity, entry, and space substitution;
- `ritl strategy-candidates` CLI surface.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-candidates examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --name r3b_layout_candidates
```

Fixture result:

```text
schema:                  ritl.strategy.candidate-space/1
id:                      544556719335f3b61c94c6659c8d9a77a5ab3dfc14e9f86a6a8f1a1293cafdeb
source choice space:     7f6797ff8eddb993052e767ef24f49f6002ff323e4c594b59c3294d744177fbd
entries:                 16
proposal rejected:       12
rule rejected:            1
admitted:                 3
admission scope:         applied-strategy-step
max fiber visits:        1000000
max memory states:       1000000
audit status:            canonical
```

The structurally proposable fusion is rejected at `Application` because the
actions are `add -> relu`, while the registered R2 fusion rule requires
`conv2d -> relu`. The admitted set contains two `TileAdd` steps and one
`TransposeLayout` step. R3B performs no cost ranking and makes no optimality,
deadline, or measured-performance claim. R3C is the next boundary.
