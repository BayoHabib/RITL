# Research Milestone R2F validation record

Source: physical-state composition and initial placement milestone in the
non-normative R2 phase of `ROADMAP.md`.

Implemented scope:

- typed layout/placement state on every strategy-pipeline boundary;
- exact physical-state continuity checks during composition and recursive
  audit;
- content-addressed `PlaceLayout` transactions;
- exact preceding-layout and selected-value identity checks;
- fixed `store0` placement with explicit capacity and byte offset;
- eight-byte alignment and capacity validation for rank-2 `f64` values;
- private-field `ritl.placement.candidate/1` candidates;
- private-field `ritl.placement.machine-open-resources/1` records;
- exact placed peak and residual capacity;
- typed `place-layout` strategy steps;
- CLI syntax `place:value:capacity_bytes:offset_bytes`;
- audited `tiling -> layout -> placement` end-to-end composition;
- rejection of physical-state discontinuity, misalignment, capacity overflow,
  stale nested artifacts, and tampering.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z;place:ex_z:64:8" --name "R2F placement walkthrough"
```

Placement fixture result:

```text
shape:                         [2, 3]
layout physical span:          6 f64 elements
store:                         store0
store capacity:               64 bytes
placement offset:              8 bytes
placed footprint:             48 bytes
placement end:                56 bytes
capacity slack:                8 bytes
alignment:                     8 bytes
```

Heterogeneous pipeline result:

```text
step kinds:                  tile-add -> transpose-layout -> place-layout
exact logical edges:        2
physical layout edges:      1
closed scoped obligations: 25
open scoped obligations:   24
audit_status: canonical-and-continuous
pipeline_status: partial
```

At the R2F boundary, multiple stores, links, routes, and transfer events were
still open. R2G adds the first explicit two-store transfer declaration; cache
behavior, timed legality, bandwidth, latency, backend code, and measurements
remain later boundaries. Logical access incidence is still not physical
traffic.

Workspace result: 308 unit tests passed, 0 failed, plus successful doc tests.
