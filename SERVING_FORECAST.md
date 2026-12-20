# Serving with estimated output lengths

How expensive is a wrong length estimate when the scheduler can reconsider
its decision after each token? This experiment varies the estimates and
keeps the simulator, physical inputs and objective from
[laboratory A](SERVING_COMPLETION.md) fixed. A needs prefill. B and C
occupy both KV slots. No further requests arrive.

## Run a counterexample

```sh
cargo build --release -p ritl-cli
target/release/ritl serving-lab-a --weights 8,3,1 --tokens 4,6,3 \
  --prefill-ticks 1 --pair-ticks 37 --policy estimated-completion --estimates 4,3,6
target/release/ritl serving-lab-a --weights 8,3,1 --tokens 4,6,3 \
  --prefill-ticks 1 --pair-ticks 37 --policy optimal
```

| Information available | First action | First slot free | A finishes | Weighted ticks |
| --- | --- | ---: | ---: | ---: |
| Estimated totals (4,3,6) | B | 120 | 201 | 2,229 |
| Known totals (4,6,3) | C | 60 | 141 | 1,971 |

B is still running after its third token. The prefill stays blocked.
Changing just the actual lengths to (4,3,6) makes the same first three
decisions optimal. Only after the third token can the scheduler distinguish
these two worlds. It then prefills A in the second world.

- `--tokens` supplies actual totals to the simulator. `--estimates` supplies
  predicted totals to the scheduler. Both accept integers 1 through 32 in
  A,B,C order. Estimates are mandatory for `estimated-completion` and
  rejected with any other policy.
- Default output and `--policy all` keep the six previous traces. They never
  invent predictions. Use the explicit policy to run this experiment.
- Rust callers can pass `ServingPolicy::EstimatedCompletion { estimates }`
  to `run_serving_policy`. The policy identity includes the three estimates.
  Downstream exhaustive matches must handle the new variant. The simulator
  retains the real arena and transitions for auditing. Even with perfect
  estimates the policy makes no optimality or FCFS guarantee.

## What the planner observes

The simulator constructs an independent planning arena from public
weights, service durations and predicted lengths. Each decision receives
the legal actions. Feedback consists of the committed action and three
completion flags. The feedback channel contains no true remaining counts,
real arena identifier, state digest or uncommitted simulator transition.
A test checks indistinguishable histories with different optimal choices.

For an unfinished resident i the planner uses
`max(1, initial_estimate[i] − emitted[i])`. Only a committed decode
increments the counter, once per request in the batch. A real end flag
overrides the estimate immediately. Prefill starts A at its full
estimated length. A surviving request can therefore keep an estimate of
one for several steps.

At each step the planner checks its legal actions against the simulator's
and uses the [completion solver](SERVING_COMPLETION.md) entirely inside
its own model. Only the chosen action is run on the simulator. Actual
completion times determine the score. Predicted finishes inside candidate
tails never release real KV slots. Replay reconstructs the policy from
the run record, including the estimates.

## Reproduce the study

Use the release binary above and Python 3.12 with assertions enabled.
The scripts use the standard library. The timing test is separate from
the deterministic CSV.

```sh
cargo test -p ritl-serving
cargo test -p ritl-cli --test serving
python3 -B tools/serving_forecast.py --output target/forecast.csv
cargo test --release -p ritl-serving time_forecast_decisions -- --ignored --nocapture
```

The Python validator uses token-by-token dynamic programming on both
real and projected states. It checks each Rust action including tie
breaks, reconstructs costs from completion times and verifies the
claim. The following three sections can be run separately with
`--section replay`, `--section new` or `--section paired`.
In the CSV, P means prefill A and + joins two requests in a batch.
`optimal_after_first` fixes the policy's first action and solves the
remainder with true lengths. It can match the optimum even when the
first action differs from the canonical one.

### Exact estimates

The 4,164 historical instances reproduce the prior completion solver's
full paths and costs under exact estimates. These instances also match
the archived J2 scores, first actions, slot release times and A completion
times. On the two new suites the reference is the Rust Bellman solver
with true lengths and an independent Python oracle. No physical instance
is repeated across suites.

### Length perturbations

Seed 910447 generates 1,024 distinct instances with independent uniform
integer draws for weights 1–9, lengths 1–8, prefill 1–50 and pair time
12–50. Every row of this table uses the same 1,024 physical inputs.
Relative regret is 100 times the excess weighted completion cost divided
by the optimum. The p95 is the nearest-rank percentile.

| Predicted totals | Optimal runs | Mean regret | p95 | Maximum | Strict first-action losses |
| --- | ---: | ---: | ---: | ---: | ---: |
| Exact | 1,024 | 0% | 0% | 0% | 0 |
| Half, rounded up | 867 | 0.77% | 5.56% | 26.84% | 44 |
| Double | 939 | 0.31% | 1.71% | 15.05% | 5 |
| Opposing errors on B and C | 641 | 4.70% | 24.59% | 79.36% | 244 |
| Constant four | 682 | 4.37% | 24.10% | 146.25% | 213 |

In the opposing treatment, A is exact. B is halved and C doubled at
even zero-based indices, and vice versa at odd indices. The first three
perturbations use actual lengths to generate synthetic predictions before
the run. A constant four is the only predictor here independent of
actual length. No estimator has been trained.

Wrong first actions explain only part of the loss. With halved predictions,
113 of the 157 suboptimal runs still had an optimal continuation after
their first step. In the worst constant-four case (index 384), the model
spends 160 ticks finishing B. C could have freed a slot in 20 ticks.
A finishes at 203 instead of 63 and the cost is 2,593 instead of 1,053.

### Updating an exhausted estimate

The offline `expand_python` alternative doubles a live request's predicted
total when the emitted count reaches that total, up to 32. Under half
lengths, mean regret drops from 0.7654% to 0.5994%. This helps 61 runs,
ties 933 and hurts 30. Under opposing errors it helps 33 and hurts 11.
The worst opposing and constant-four cases persist. The experiment
does not establish dominance, so this alternative remains offline.

### Paired test at fixed absolute error

The preceding comparison changes both error size and direction. After
seeing those results, a separate test fixed each resident's absolute error
at one token on 1,024 new cases (seed 910448). The same ranges apply,
except B and C have 2–8 tokens to avoid clipping. A is always exact.
Each case uses four combinations of errors on (B,C). Both groups expose
each resident to each error sign exactly once.

| Sign group | Errors | Optimal runs / 2,048 | Mean regret | p95 | Maximum |
| --- | --- | ---: | ---: | ---: | ---: |
| Aligned | (−1,−1), (+1,+1) | 1,891 | 0.1754% | 1.1518% | 11.4848% |
| Opposite | (−1,+1), (+1,−1) | 1,713 | 0.7963% | 5.9233% | 30.2857% |

For each physical case, subtract the average regret of the aligned pair
from the average for the opposite pair. The mean difference was **+0.621
percentage points**. Opposite errors were costlier in 199 cases, tied in
820 and cheaper in five. A descriptive 95% paired bootstrap interval was
+0.521 to +0.724 points. The script resamples 1,024 whole cases with
replacement 5,000 times using seed 910449 and reports the nearest-rank
2.5th and 97.5th percentiles. This describes variation under this synthetic
generator only. The table's p95 values pool the two runs in each group.

- At index 804 the weights are (9,6,9), lengths (1,3,2), prefill 32
  and pair time 40. Both aligned forecasts select C and cost 2,100.
  Predicting (1,2,3) selects B and costs 2,736. The other opposite
  forecast also selects C and costs 2,100.
- At index 505, both opposite forecasts cost 2,141. The aligned forecasts
  cost 2,232 and 2,141. The sign comparison is not a universal rule.

Both sign groups have identical per-request absolute errors. A predictor
evaluation should also track scheduling regret and the chosen first
action. A lower token error alone cannot distinguish these treatments.

### Decision timing

The release timing test alternates the known-length and estimated
planners over the same 69 histories from five fixed exact paths. Each
history has a warmup and 50 timed decisions per planner. Across five
runs of 3,450 measurements per planner, median p95s were 119.02 µs for
known lengths and 154.36 µs for estimates. The median of within-run
p95 ratios was 1.125. The two medians need not have the same ratio.
Timing includes the forecast's legal-action consistency check and
candidate evaluation. It excludes creating the observations, applying
the chosen real step, updating the planner and any predictor training
or inference. This shared-sandbox timing cannot establish decoder throughput.

The full CSV has 13,380 rows from 6,212 distinct physical inputs.
The exact model uses only three requests, two KV slots and deterministic
durations. All results depend on this setting.
