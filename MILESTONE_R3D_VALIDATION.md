# Research Milestone R3D validation record

Implemented scope:

- content-addressed `ritl.strategy.io-analysis-policy/1` records;
- content-addressed `ritl.strategy.io-analysis-space/1` records;
- exact R3C feasibility-space and independent I/O-policy binding;
- preservation of all R3A/R3B rejections and R3C non-admitted states;
- exact projection of each eligible rebuilt Execution, Materialization, and
  Dataflow tuple;
- complete-object no-recomputation finite state games;
- exact finite shortest-path witnesses and atomic-capacity infeasibility;
- typed projection, exact-game, and analytical-bound `open` stages;
- compulsory and exhaustive global weighted-partition lower bounds;
- evidence identities covering policies, projections, state graphs, exact
  witnesses, and analytical witnesses;
- full R3A -> R3B -> R3C -> R3D reconstruction during audit;
- `ritl strategy-io-analysis` CLI surface;
- no physical-traffic, timing, measurement, ranking, or optimality claim
  outside the exact declared game.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-io-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --io-max-states 1000000 --io-max-orders 1000000 --name r3d_layout_io
```

Primary fixture result:

```text
schema:                       ritl.strategy.io-analysis-space/1
id:                           53db040fd26b09c9edf2a2aaba3f0db3e802ec433e33aa4ebe9673607ee52d94
entries:                      16
preserved rejections:         13
feasibility not admissible:    0
analysis open:                 0
finite:                        3
I/O infeasible:                0
game model:                   complete-object,no-recomputation
traffic scope:                logical-two-level-game
ranking scope:                none
```

Per-candidate exact results:

```text
TileAdd(2):       optimum=48 B, lower_bound=48 B, states=345,  edges=1302
TileAdd(3):       optimum=48 B, lower_bound=48 B, states=1405, edges=6655
TransposeLayout:  optimum=48 B, lower_bound=48 B, states=21,   edges=39
```

Discriminating cases:

```text
fast capacity 0 B:    finite=0, io_infeasible=3, analysis_open=0
state limit 1:        finite=0, io_infeasible=0, analysis_open=3
R3C capacity omitted: feasibility_not_admissible=3, finite=0
```

The 48-byte result is an exact optimum only for the declared logical
complete-object game and boundary conditions. It is neither observed nor
predicted physical traffic. R3E compatible-plan Pareto pruning is the next
boundary.
