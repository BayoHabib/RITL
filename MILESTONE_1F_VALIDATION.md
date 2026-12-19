# Milestone 1F — Validation record

This record separates static/independent checks from validation performed by
the Rust compiler. A static pass is not a substitute for `cargo check` or
`cargo test`.

Validation date: 2026-08-23  
Host toolchain: Windows, `rustc 1.98.0`, `cargo 1.98.0`

## Validation summary

| Check | Status | Evidence |
|---|---|---|
| Parse all Cargo manifests with Python `tomllib` | PASS (static) | 11 manifests parsed as valid TOML |
| Delimiter-aware structural scan of changed Rust sources | PASS (static) | All six listed sources reported `OK` |
| Independent finite product-state sanity model | PASS (static) | Expected 1F state/transition counts reproduced |
| `cargo check --workspace` | **PASS** | Dev profile checked successfully |
| `cargo test --workspace` | **PASS** | 51 unit tests passed, 0 failed; all doc-test targets passed |
| CLI conformance runs | **PASS** | Fusion 2/1, stutter 4/4, tiled add 5/5; safety and exact refinement proved |

## Static structural checks

The delimiter-aware scan reported:

```text
crates/ritl-syntax/src/ast.rs: OK (ok)
crates/ritl-syntax/src/parser.rs: OK (ok)
crates/ritl-hir/src/lib.rs: OK (ok)
crates/ritl-execution/src/lib.rs: OK (ok)
crates/ritl-proof/src/lib.rs: OK (ok)
crates/ritl-cli/src/main.rs: OK (ok)
```

These checks cover balanced source structure only. They do not establish type
correctness, borrow correctness, linkage, or test behavior.

## Independent product-state sanity model

The finite model reproduced the following expected BFS sizes:

| Case | Reachable product states | Checked structural transitions |
|---|---:|---:|
| Fusion | 2 | 1 |
| Operational stutter | 4 | 4 |
| Tiled add | 5 | 5 |

The independent counts correspond to the expectations encoded by the
Milestone 1F Rust tests. They were subsequently confirmed by both
`cargo test --workspace` and direct CLI certification runs.

## Compiler validation

The mandatory commands were run from the workspace root and both completed
successfully:

```bash
cargo check --workspace
cargo test --workspace
```

The test run executed 51 unit tests across the workspace with no failures. It
also ran every doc-test target; none contained executable tests and all passed.

## CLI conformance validation

The built debug CLI was run with `traces`, `safety`, and `certify` for all three
Milestone 1F examples:

| Example | Structural traces | Safety | Product states | Weak transitions | Exact refinement |
|---|---:|---|---:|---:|---|
| `fused_chain_weak_simulation.ritl` | 1 | PROVED | 2 | 1 | PROVED |
| `operational_stutter_weak_simulation.ritl` | 2 | PROVED | 4 | 4 | PROVED |
| `tiled_add_weak_simulation.ritl` | 2 | PROVED | 5 | 5 | PROVED |

The pre-1F direct-construction path was retained and its regression test still
certifies the original three action/operator pairs.
