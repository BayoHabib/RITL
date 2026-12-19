# Milestone M1 validation

Status: VALIDATED on 2026-08-23. Chapter 1 / M1 is closed for the finite Core
0.1 scope described in `MILESTONE_1_SPEC.md`.

## Canonical typed semantic graph

- `book_matmul_bias_relu_builds_complete_typed_semantic_tuple`: PASS.
- `book_matmul_bias_relu_rejects_swapped_ports_and_bad_bias_extent`: PASS.
- `book_matmul_bias_relu_keeps_execution_distinct_and_exactly_typed`: PASS.
- `ritl semantic-ir examples/typed_matmul_bias_relu.ritl`: PASS; 6 values,
  3 operators, 2 direct dependencies, topological order length 3.
- `ritl execution-ir examples/typed_matmul_bias_relu.ritl`: PASS; the separate
  candidate has three exact direct-reference actions.

## Canonical timing test

`projected_residual_matches_book_critical_path_and_slack` checks:

- strictly positive duration construction (`0` is rejected);
- critical path and witness chain;
- all earliest starts;
- all latest starts and slacks at target 12;
- explicit rejection of target 11 below the critical path.

Observed: PASS.

## Workspace gate

- `cargo fmt --all -- --check`: PASS.
- `cargo check --workspace`: PASS.
- `cargo test --workspace`: PASS — 70 unit tests, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS.

The result is precedence-only abstract timing under unlimited overlap and no
conflicts, exactly as scoped by Chapter 1. It is not a machine-time prediction.
