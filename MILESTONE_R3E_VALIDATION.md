# Research Milestone R3E validation record

Implemented scope:

- content-addressed `ritl.strategy.pareto-policy/1` records;
- content-addressed `ritl.strategy.pareto-space/1` records;
- exact R3D source-space and Pareto-policy binding;
- four frozen exact logical minimization axes;
- compatibility identities covering semantic target, upstream spaces and
  policies, I/O game assumptions, and logical accounting convention;
- jointly attained vectors tied to one strategy's resource and I/O evidence;
- strict exact Pareto dominance with every dominator retained;
- explicit ineligibility for rejection, R3C non-admission, R3D open, and I/O
  infeasibility;
- positional retention of frontier, dominated, and ineligible entries;
- full R3A -> R3B -> R3C -> R3D -> R3E reconstruction during audit;
- `ritl strategy-pareto-analysis` CLI surface;
- no model-based ranking, physical-performance, or global-optimality claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pareto-analysis examples/layout_walkthrough.ritl --plan layout_values --geometry registered --tile-counts 2,3 --max-choices 1000 --max-fiber-visits 1000000 --max-memory-states 1000000 --sequential-logical-capacity-bytes 64 --io-fast-capacity-bytes 1024 --io-max-states 1000000 --io-max-orders 1000000 --name r3e_layout_pareto
```

Fixture result:

```text
schema:               ritl.strategy.pareto-space/1
id:                   9130638886888ad38bfec6da74aeff4776cbddc79c57314572fe44f0f316ed71
compatibility class:  8a9debcef2671df0438a16edb2922cb0efd63ed0b3a8727783d7cc04bc07ab91
entries:              16
ineligible:           13
frontier:              1
dominated:             2
objective family:     coordinatewise-nondecreasing
claim scope:          exact-logical-coordinates-only
ranking scope:        none
```

Exact points and witnesses:

```text
TransposeLayout  (48,240,5,48)   frontier
TileAdd(2)       (48,528,11,48)  dominated by TransposeLayout
TileAdd(3)       (48,720,15,48)  dominated by TileAdd(2), TransposeLayout
```

Equality never establishes strict dominance, and differing compatibility
classes are never compared. The frontier preserves minimizers only for a
separately justified coordinatewise-nondecreasing objective over exactly these
four logical coordinates. R3F model-based ranking is the next boundary.
