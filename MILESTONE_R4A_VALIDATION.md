# Research Milestone R4A validation record

Implemented scope:

- separate `ritl-backend-triton` workspace crate;
- content-addressed `ritl.backend.triton.implementation/1` records;
- content-addressed `ritl.backend.triton.binding/1` records;
- content-addressed `ritl.backend.triton.registry/1` records;
- one-action and canonical multi-action fragment targets;
- exact Execution and semantic-certificate identity binding;
- rejection of unknown, duplicate, noncanonical, and certificate-uncovered
  actions;
- independently derived logical input/output boundary;
- exclusion of fragment-internal execution values from the ABI;
- backend-independent target identity and separate implementation identity;
- explicit `DerivedProof`, `Open`, and `Absent` semantic/backend/compiler
  evidence states;
- binding and registry reconstruction audits;
- `ritl triton-registry` CLI surface;
- no source lowering, Triton compilation, GPU execution, backend-refinement,
  compiler-fact, or performance claim.

Validation commands:

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- triton-registry examples/fused_chain_weak_simulation.ritl --claim fused_chain_exact --actions Fused --module fixture_kernels --entry fused_add_scale --source-sha256 3333333333333333333333333333333333333333333333333333333333333333 --name r4a_fused_registry
```

Fixture result:

```text
schema:               ritl.backend.triton.registry/1
id:                   630cdc85733656bb851d3e3823e045b5f83e19bcc670c206618f8405365e3873
bindings:             1
target actions:       0 (Fused)
logical inputs:       0 (ex_x)
logical outputs:      1 (ex_y)
semantic evidence:   DerivedProof
backend refinement:  Open
compiler evidence:   Absent
```

The multi-action tiled-add fixture independently derives inputs `ex_x, ex_y`
and output `ex_z`, excluding both partial values from its external boundary.
A negative fixture that substitutes the semantic-certificate identity is
rejected as a noncanonical binding.
