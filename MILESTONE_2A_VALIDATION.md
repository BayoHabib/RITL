# Milestone 2A — validation record

Validation date: 2026-08-23

## Environment

```text
rustc 1.98.0 (88d9e12ae 2026-08-18)
cargo 1.98.0 (797e8a9bc 2026-08-05)
host: x86_64-pc-windows-msvc
OS: Microsoft Windows 10.0.26200
```

## Final commands actually executed

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo test --workspace` | PASS — 66 unit tests, 0 failed; all doc-test targets passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |

## Mathematical conformance

| Instance | Result | DP states | Transitions |
|---|---|---:|---:|
| base `a,b<c<d` | profiles `[3,8,12,4,2]` and `[3,10,12,4,2]`; `B_local=B_seq*=12 B` | 6 | 6 |
| exact DP | unique optimum `a1,a2,b,j`, `B_seq*=9 B`; alternate peaks `16 B` | 7 | 8 |
| projected residual | trace peaks `16/16/16/12 MiB`; `B_local=B_seq*=12 MiB` | 10 | 12 |

The optimizer is the memoized recurrence over order ideals. Exhaustive trace
enumeration is used only in a small-DAG property test, where it matches the DP.
Additional passing properties cover capacity monotonicity, baseline
translation, source declaration order, and canonical live-set ordering.

The memory-frontier test demonstrates both required distinctions: at `B=9 B`
a locally permitted first choice can lead to a dead end, and at `B=8 B` the
initial local frontier is non-empty although the exact global decision is
infeasible.

## Projected-residual CLI evidence

`memory-opt` produced:

```text
minimum logical peak: 12 MiB
baseline: 0 B
total declared peak: 12 MiB
local lower bound: 12 MiB
optimal trace: C1 -> R1 -> C2 -> Cs -> J -> R2
explored ideal states: 10
transition evaluations: 12
materialization fingerprint: a47723ca301b7979cb2502dbe32ffa562c6f3c499a3b4a63b3f6cbe63f254961
resource certificate id: 7c0c1843963bbe23bd187b59d8a9a68296b9062c368bf7dec280c6a10d5f0532
status: Exact<Bytes> by DerivedProof
```

`memory-check --capacity "12 MiB"` returned feasible with that trace.
`memory-check --capacity "8 MiB"` returned infeasible with exact minimum
`12 MiB`.

## Core 1F non-regression

All required commands were executed. Projected residual retained 4 traces,
10 safe configurations, independence confluence, verified 3-binding parameter
identity, and exact direct refinement. Fork/join direct construction remained
proved. Fusion, operational stutter, and tiled-add weak simulations retained
their expected `2/1`, `4/4`, and `5/5` state/transition counts. The two negative
safety fixtures still fail as expected. Full outputs are frozen in
`MILESTONE_2A_BASELINE_VALIDATION.md`.

A regression test also proves that adding a materialization declaration leaves
the Core execution candidate fingerprint unchanged.

## Diagnostics and negative coverage

Passing tests cover unknown producer/consumer/execution/value, illegal source
producer, missing non-source producer, duplicate plan-local name and consumer,
invalid unit, byte overflow, producer/consumer precedence mismatch, malformed
ideals/traces, and explicit DP resource-limit failure.

The post-handoff acceptance audit also renamed the entire auto-derived dense
prototype as `UncertifiedExecutionIncidenceModel`, strengthened independent HIR
validation, added coded `M2xxx/M3xxx/M4xxx` runtime diagnostics, checked the
current cut in local-frontier decisions, and added a source-to-Execution-closure
precedence rejection test.

## Known open issues

No known 2A correctness failures. Exact DP is intentionally exponential in the
number of reachable ideals; callers must provide a state limit, and exhaustion
returns `ResourceLimit` rather than an approximate answer. Physical reservation,
workspace, placement, alignment, fragmentation, traffic, and machine capacity
are deliberately unsupported until later milestones. The legacy
`liveness`/dense-unpadded API remains clearly identified as an uncertified
debug path and is not used by the four certified explicit-plan commands.
