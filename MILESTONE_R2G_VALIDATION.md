# Research Milestone R2G validation record

Source: explicit-store/link/transfer milestone in the non-normative R2 phase
of `ROADMAP.md`.

Implemented scope:

- layout, placement, and movement identities in pipeline physical state;
- content-addressed `TransferPlacement` transactions;
- exact preceding-placement and selected-value identity checks;
- direct reuse of Chapter 2 stores, directed links, finite hierarchy, and
  transfer-action types;
- fixed initial hierarchy `store0 -> link0 -> store1`;
- one complete-object transfer event with no affine timing model;
- destination byte capacity, alignment, and footprint checks;
- private-field `ritl.transfer.candidate/1` candidates;
- private-field `ritl.transfer.machine-open-resources/1` records;
- exact per-store occupied peaks and tail slack;
- exact per-link payload, message count, transfer-event count, and complete-
  object transaction granularity;
- typed `transfer-placement` strategy steps;
- CLI syntax
  `transfer:value:destination_capacity_bytes:destination_offset_bytes`;
- audited `tiling -> layout -> placement -> transfer` composition;
- rejection of physical-state discontinuity, destination misalignment,
  capacity overflow, stale nested artifacts, and tampering.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:64:8;transfer:ex_z:64:0" --name "R2G transfer walkthrough"
```

Transfer fixture result:

```text
source store:                  store0
source interval:               [8, 56)
destination store:             store1
destination interval:          [0, 48)
store capacities:              64, 64 bytes
per-store placed peaks:        48, 48 bytes
directed link:                 link0 / store0 -> store1
link payload:                  48 bytes
link messages:                  1
transfer events:                1
transaction granularity:       complete object / 48 bytes
link affine timing model:      absent/open
```

Heterogeneous pipeline result:

```text
step kinds:                  tile-add -> transpose-layout -> place-layout -> transfer-placement
exact logical edges:        3
physical layout edges:      2
physical placement edges:   1
closed scoped obligations: 32
open scoped obligations:   28
audit_status: canonical-and-continuous
pipeline_status: partial
```

At the R2G boundary, path routing and partitioned transfers remained open. R2H
adds one explicit equal partition and two-hop path; augmented precedence,
replica episodes, timed transfer intervals, service rates, device binding,
cache behavior, latency, backend code, and measurements remain later
obligations.

Workspace result: 308 unit tests passed, 0 failed, plus successful doc tests.
