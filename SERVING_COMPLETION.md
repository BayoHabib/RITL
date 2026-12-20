# Exact scheduling by completion order in laboratory A

`CompletionOptimal` solves the same finite problem as `BellmanOptimal`. It
computes a successor's optimal cost from the remaining lengths, weights and
service durations. It needs no recursion, token-level search or memoized
states. The ordinary checked transition still runs for each candidate first
action and for the chosen step.

```sh
cargo run -q -p ritl-cli -- serving-lab-a --policy completion-optimal \
  --weights 8,3,1 --tokens 4,6,3 --prefill-ticks 1 --pair-ticks 37
```

On this input the [dual rollout](SERVING_ROLLOUT.md) starts with B and
scores 2,229 weighted ticks. The completion solver finishes C at tick 60,
finishes A at 141 and finishes B at 261. The cost is
`8 × 141 + 3 × 261 + 60 = 1,971`. Run with `--policy optimal` to compare
the full Bellman trace. Both policies use the existing canonical tie break,
including when several first actions share the optimum.

## Domain and decision rule

Three requests are known from the start. Only A needs prefill. B and C
occupy the two KV slots. One singleton token costs s = 20 ticks, a pair
costs d positive ticks, and A's prefill costs p positive ticks. The
objective is the sum of weighted completion times. The following argument
also covers every reachable successor of this initial state.

At each step, score every legal first action by its duration times the
unfinished weight plus the exact remaining cost. Choose the least score
in canonical action order. The remaining cost requires only these cases.

- With no outstanding prefill and at most one resident, charge its remaining
  singleton service. The empty state costs zero.
- With one free slot and A waiting, compare finishing the resident before
  prefill with prefilling immediately and solving the two-resident problem.
  Any partial singleton prefix that leaves the resident unfinished can
  move after prefill without changing a completion time. With no resident,
  prefill A and finish it alone.
- With two residents, compare finishing either one alone with pairing them
  until one or both complete. Charge the duration up to that completion
  at the entire unfinished weight, then solve for the survivor and any
  waiting A. A simultaneous finish leaves no resident.

The last rule needs justification because a mixed sequence of singleton
and paired tokens is legal. The proof below shows why one of the three
prefixes suffices to compute the value. The executed path can still mix
actions in a tie.

## Why three prefixes suffice

Let i be a resident that finishes first, with x tokens left, and let j
have y tokens left. Any singleton steps for j before i finishes can move
just after i finishes. This advances i, keeps j's work feasible and delays
no completion. This also works for a simultaneous finish. Thus we need
only consider x − k singleton steps for i followed by k pairs, for integer
k between 0 and L = min(x,y). The prefix takes

```text
T(k) = x s + (d − s) k
```

and leaves m = y − k tokens of j. If j also finishes at k = L, doing the
pairs first and then finishing i's excess alone can only advance j.
Consequently both endpoints are covered by the three prefixes above.

**No waiting job.** The objective for a fixed first finisher is
`T(k)(wᵢ + wⱼ) + m s wⱼ`. It is affine in k, hence a minimum occurs at
an endpoint. This proves the two-resident rule after A has been admitted.

**A still waiting.** Write W = wᵢ + wⱼ + wₐ and let a be A's decode length.
After charging T(k)W, the alternatives are to drain j before prefill, or
prefill A and then either drain one job alone or pair to the next finish.
The drain alternatives are affine in k. For the paired alternative the
full cost is

```text
T(k) W + p (wₐ + wⱼ) + min(m,a) d (wₐ + wⱼ)
       + s max(a − m, 0) wₐ + s max(m − a, 0) wⱼ.
```

As k increases across m = a, its slope changes from
`(d − s) W − s wⱼ` to `(d − s) wᵢ − s wⱼ`. When d ≥ s the slope can
only decrease, so this piecewise affine function is concave. When d < s
both slopes are negative. In either case an endpoint attains the minimum.
At m = 0 the direct drain alternative already charges only A's service
after the prefix. Extending any prefill-first formula to m = 0 can only
overcharge the completed j there. This cannot remove a better endpoint.

Taking the least of the alternatives and both orientations proves the
rule. Each candidate tail has bounded work and constant auxiliary space
for this model. Producing the full trace still takes one step per action.
The implementation compares the realized objective to the initial
projection before emitting `ExactFiniteArena`. Bellman remains independently
implemented as a token-level oracle.

This result depends on constant service durations, known lengths, a single
waiting prefill and at most two residents. New arrivals, variable batch
times, more slots or a different objective require a new argument.

## Reproduction

Use the Rust workspace and Python 3.12 with its standard library. A fresh
clone can generate its ignored lockfile with `cargo generate-lockfile`.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --release -p ritl-serving sweep_completion_states -- --ignored --nocapture
cargo build --release -p ritl-cli --locked
python3 -B tools/serving_study.py --output target/serving-study.csv
cargo test --release -p ritl-serving time_serving_decisions -- --ignored --nocapture
cargo test --release -p ritl-serving time_exact_policy_runs -- --ignored --nocapture
```

The sweep compares 78,732 nonterminal values from 2,187 arenas against
the Bellman table, including states off the selected trace. It uses
weights 1 through 3 in each position, lengths (1–3, 3, 3), prefill times
1, 20 and 50 and paired durations 1, 19, 20, 21, 30, 39, 40, 41 and
the maximum u32. A separate test covers three 32-token requests with
maximum weights and durations, requiring a wider objective than u64.

## Study design and results

The Python harness enumerates token actions independently, recomputes
optimal costs and canonical decisions by dynamic programming, and checks
both exact Rust paths against them. It also replays the two rollout
decisions and reconstructs all six costs from completion dates. The CSV
reports the projected dual score before re-planning and the best achievable
cost after fixing its first action.

The offline third continuation completes the shortest resident when A is
blocked, breaking ties by request ID, then follows the weighted singleton
rule. The three-tail rollout chooses the lowest projection of this policy
and the two original continuations after each candidate step. It remains
a Python experiment. The control column `shortest_then_weighted` applies
the third continuation directly, without a rollout.

| Suite | Cases | Dual optimal | Three tails optimal | Completion optimal | Dual max gap | Three tails max gap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Grid | 324 | 324 | 324 | 324 | 0% | 0% |
| Extension | 512 | 506 | 506 | 512 | 1.09% | 1.09% |
| Stress | 256 | 253 | 254 | 256 | 13.09% | 0.98% |
| Previous holdout | 512 | 504 | 506 | 512 | 7.39% | 3.42% |
| Fresh | 2,048 | 2,018 | 2,025 | 2,048 | 7.39% | 3.26% |
| Control | 512 | 508 | 508 | 512 | 2.53% | 2.53% |
| **Total** | **4,164** | **4,113** | **4,123** | **4,164** | **13.09%** | **3.42%** |

Relative gap is cost divided by the optimum, minus one. Each row uses
distinct inputs. The first three suites come from `serving_validate.py`.
The previous holdout and fresh suites use seeds 910444 and 910445,
weights 1–9, lengths 1–8, prefill 1–50 and pair time 12–50. The control
suite uses seed 910446, weights (1, 8–16, 1–2), A length 1–8, B length
3–8, C length 1 through B length minus one, prefill 1–50 and pair time
21–50. The generator skips repeats across suites.

- All 17 historical dual misses lost optimality on the first action,
  even given an optimal remainder. Compared with the canonical optimum,
  the dual released a slot later in nine cases and earlier in eight.
  Completing A earlier alone is also insufficient. With weights (4,4,2),
  lengths (4,2,3), prefill 1 and pair time 29, the dual completes A at
  121 instead of 148 but scores 1,006 instead of 1,000.
- On the fresh suite, the third tail improves seven cases and leaves the
  other 2,041 costs unchanged. The mean gap falls from 0.02776% to
  0.01339%. On the control suite it changes no rollout costs. Applying
  the shortest-first continuation directly loses to the dual on 508 of
  those 512 inputs.
- The completion solver removes the residual gaps under the stated
  assumptions. The two rollouts and the independent Bellman oracle remain
  available for comparison. No dominance over the dual is claimed for the
  offline third tail.

## Local decision and trace timings

The release measurements use the five arenas in `timing_arenas()` and
Rust 1.98.0. Timings are wall-clock CPU experiments in a shared sandbox.
The two tests answer different questions.

- **Decision cost against the dual.** Both solvers see the same 501
  nonterminal states. After a warmup, each state is measured ten times
  per solver with alternating order. Timing covers `choose_action`,
  including checked candidate transitions. It excludes preparing the
  legal action list and applying the winner. Across five runs of 5,010
  decisions per policy, the median of the p95s was 149.84 µs for
  completion and 153.28 µs for dual. The paired p95 ratios ranged from
  0.934 to 1.024, below the preselected 1.25 budget. The small difference
  in either direction is inconclusive.
- **Full exact traces against Bellman.** After a warmup and equality check,
  each block runs five complete policies, once per arena. Bellman reuses
  its memo within each trace. Timing includes trace construction and
  excludes arena construction, a separate replay audit and I/O. Across
  ten alternating blocks the median total was 55.95 ms for Bellman and
  7.14 ms for completion. The median paired ratio was 7.75×, ranging
  from 7.20× to 8.43×. This measures the cost of producing scheduling
  traces on these inputs. It makes no prediction of LLM throughput.
