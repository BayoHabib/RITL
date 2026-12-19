# Milestone R8A/R9A - finite serving validation

## Scope

This milestone implements the first finite executable serving arena derived
from the Chapter 8 stateful and Chapter 9 online-scheduling interfaces. It is a
semantic and algorithmic laboratory, not a calibrated LLM serving benchmark.

The arena contains three requests and two KV slots. Requests B and C initially
occupy both slots. A has weight 2 and cannot be prefetched until a decode action
completes one resident request. Durations use twenty exact ticks per textbook
time unit:

- prefill A: 3 ticks;
- singleton decode: 20 ticks;
- paired decode: 36 ticks.

The objective is weighted completion time. Every run records both the sum of
unfinished request weights over elapsed transitions and the direct weighted
sum of completion ticks; audit requires equality.

## Reproduced results

| Policy | First action | Objective ticks | Textbook time |
|---|---|---:|---:|
| FCFS | decode B+C | 250 | 12.50 |
| local gradient pressure | decode C | 270 | 13.50 |
| one-step rollout over FCFS | decode B | 189 | 9.45 |
| exact finite Bellman | decode B | 189 | 9.45 |

Completing B alone unlocks A's prefill after 20 ticks. The local pressure
policy misses this future feasibility effect; the rollout evaluates it through
its continuation and matches the exact finite optimum in this arena.

## Claims and boundaries

- FCFS and pressure make no optimality claim.
- Rollout claims only `NoWorseThanFcfsBaseline` for this declared model.
- Bellman claims `ExactFiniteArena`, never workload- or machine-global
  optimality.
- Arena, states, transitions, and completed runs are content-addressed and
  deterministically replay-audited.
- Arrival processes, paged KV, prefix sharing, preemption, uncertain output
  lengths, machine service calibration, and a live inference runtime remain
  open.

## Validation commands

```text
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --workspace --doc
cargo run -q -p ritl-cli -- serving-lab-a --policy all
```

Focused tests cover initial capacity blocking, resource unlocking, exact
policy values and first actions, separation of claim strengths, and rejection
of a tampered policy run.

## Local validation record - 2026-08-27

- formatting check: passed;
- workspace check for all targets: passed;
- workspace Clippy with warnings denied: passed;
- complete workspace test suite: 363 unit tests passed;
- complete workspace documentation tests: passed;
- focused serving suite: 4 tests passed;
- CLI replay: rollout produced 189 ticks (`9 + 9/20`) and the audited first
  transition `decode(B)` changed KV occupancy from 2 to 1 while making
  `prefill(A)` newly legal.
