# Milestone 2A — baseline validation

Validation date: 2026-08-23

## Host

```text
rustc 1.98.0 (88d9e12ae 2026-08-18)
cargo 1.98.0 (797e8a9bc 2026-08-05)
target/host: x86_64-pc-windows-msvc
LLVM: 22.1.8
OS: Microsoft Windows 10.0.26200
```

## Gate 0

The first formatting check exposed historical formatting differences. The
authorized `cargo fmt --all` normalization was applied, then the complete gate
was rerun in order:

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo test --workspace` | PASS — 56 unit tests, 0 failed; all doc-test targets passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |

Clippy fixes were semantics-preserving: API error documentation, canonical
pattern forms, checked integer conversion, and narrowly scoped allowances for
historical long algorithms/compact-ID casts.

## Core 1F regression commands

| Command/case | Exit | Actual result |
|---|---:|---|
| projected residual `traces` | 0 | 4 traces; 10 ideal states |
| projected residual `safety` | 0 | proved; 10 configurations; 1 terminal |
| projected residual `confluence` | 0 | proved by independence; 3 jointly enabled pairs |
| projected residual `params` | 0 | 3 bindings; manifest `7fd4adbd…d5bd` |
| fork/join `certify` | 0 | exact direct construction; 3 pairs |
| projected residual `certify` | 0 | exact direct construction; 6 pairs |
| fused chain `certify` | 0 | weak simulation; 2 states, 1 transition |
| operational stutter `certify` | 0 | weak simulation; 4 states, 4 transitions |
| tiled add `certify` | 0 | weak simulation; 5 states, 5 transitions |
| missing join `safety` | 1 (expected) | disproved at `J`, `sq` uninitialized |
| destructive alias `safety` | 1 (expected) | disproved after `A`; `sx` contains `ex_z` instead of `ex_x` |

This file freezes the pre-feature baseline. Final 2A results are recorded
separately in `MILESTONE_2A_VALIDATION.md`.
