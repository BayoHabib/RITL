# Research Milestone R2E validation record

Source: fourth applied strategy rule in the non-normative R2 phase of
`ROADMAP.md`.

Implemented scope:

- content-addressed `TransposeLayout` transactions;
- checked materialized rank-2 intermediate selection and complete access
  boundary;
- bounded finite coordinate enumeration;
- private-field `ritl.layout.candidate/1` candidates;
- dense transposed offsets and independently reconstructed inverse vector;
- complete producer/consumer access conjugacy records;
- fresh logical safety and weak-forward-simulation checks;
- exact Chapter 4 layout-conjugacy certificate;
- private-field `ritl.layout.machine-open-resources/1` records;
- explicit logical-footprint versus physical-span units;
- preservation of logical work, span, boundary incidence, and liveness;
- typed terminal layout strategy steps;
- rejection of nonterminal layout steps;
- `strategy-pipeline --steps "layout:value"` CLI support;
- audited heterogeneous `tiling -> layout` composition;
- `examples/layout_walkthrough.ritl` end-to-end fixture.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- strategy-pipeline examples/layout_walkthrough.ritl --plan layout_values --geometry registered --steps "tile:First:2;layout:ex_z" --name tile_then_layout
```

Layout fixture result:

```text
shape:                         [2, 3]
logical-to-physical offsets:   [0, 2, 4, 1, 3, 5]
conjugated action accesses:     2
physical transfer records:      0
logical materialization:       48 bytes
physical span:                  6 f64-element units
padding:                        0 f64-element units
logical resources preserved:  true
closed scoped obligations:      4
open scoped obligations:        8
```

Heterogeneous pipeline result:

```text
step kinds:                  tile-add -> transpose-layout
exact intermediate edges:   1
closed scoped obligations: 20
open scoped obligations:   18
audit_status: canonical-and-continuous
pipeline_status: partial
```

R2E does not assign a memory level or device, create addresses, infer transfer
events, calculate cache behavior, lower a backend, or predict performance.
The zero transfer count means that the current logical Dataflow contains no
physical-transfer objects; it is not a zero-traffic claim.

Workspace result: 307 unit tests passed, 0 failed, plus successful doc tests.
