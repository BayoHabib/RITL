# Dual rollout in the finite serving laboratory

The new policy asks which first action gives the best outcome if the scheduler can
choose between two ways to finish the remaining requests. It recomputes this choice
after each executed action. All three requests are known, two KV slots are available,
and only A is waiting for prefill. The objective is the sum of weighted completion
ticks. Smaller values are better.

## Reproduce a decision

```sh
cargo run -q -p ritl-cli -- serving-lab-a --policy all --weights 4,1,1
cargo run -q -p ritl-cli -- serving-lab-a --policy dual-rollout --weights 8,3,1 --tokens 4,6,3 --prefill-ticks 1 --pair-ticks 37
```

With weights 4,1,1, the original rollout picks B+C and scores 408. The dual
rollout finishes B alone, makes room for A, and matches Bellman at 275. The
second example exposes a limit. The dual policy finishes B first and scores
2229. Finishing C first instead frees a slot at tick 60 and Bellman scores 1971.

The default instance still uses weights 2,1,1, token counts 1,1,2, prefill 3 and
paired decode 36. Singleton decode always costs 20 ticks. Weight and duration
inputs are positive u32 values. The laboratory accepts 1 to 32 tokens per
request to bound the depth of the recursive oracle. Parameter order is A,B,C.
The Rust constructor is `LaboratoryAConfig::build`. The four original policy
records keep their identifiers on the default instance. The default and
`--policy all` output include the dual rollout as the fifth record, followed by
the [completion solver](SERVING_COMPLETION.md) as the sixth. The public `ServingPolicy`
and `ServingError` enums have new variants, so exhaustive matches may need
updating.

## Decision rule

For state s let F(s) be the cost of the existing FCFS policy, and W(s) the
cost of singleton service in increasing order of remaining processing time
divided by request weight, with prefill included. W considers only legal actions.
Request ID breaks ties. For a legal first action a with successor t, score

```text
elapsed(a) * unfinished_weight(s) + min(F(t), W(t))
```

Choose the smallest score and break ties in the existing canonical action order.
The original rollout uses F alone. Both policies retain exactly the same
checked state transitions for executed actions and for candidate first actions.

### Why the projected tails work

- FCFS drains both residents together until one finishes. The common prefix has
  length equal to the smaller remaining token count. At most one resident
  then needs singleton steps. A pending prefill can only follow this drain.
- Under W, the chosen request becomes strictly cheaper relative to its weight
  at every step. No other request becomes eligible before it finishes.
  Compressing the entire service of that request into one completion charge
  therefore preserves the result. Integer cross products implement the
  ratio comparison. A full cache still prevents early prefill.
- Let V(s) = min(F(s), W(s)). The first action of whichever continuation
  attains V(s) is feasible. The minimum first-action score is at most V(s),
  since V at the successor is bounded above by that continuation's remaining
  cost. Summing these inequalities to the terminal state bounds the realized
  cost by V(initial), hence by F(initial). The implementation checks the
  FCFS bound on the realized run. This argument gives no dominance over the
  original rollout. The [completion solver](SERVING_COMPLETION.md)
  and Bellman both solve this finite problem exactly.

The projections depend on this finite arena. Arrivals, variable token
durations, additional KV slots or several pending prefills require revalidation.

## Independent checks

```sh
cargo test -p ritl-serving
cargo test -p ritl-cli --test serving
cargo build --release -p ritl-cli
python3 tools/serving_validate.py --output target/serving.csv
```

The Python harness uses the standard library. It checks all six traces for
legality and reconstructs costs from completion times. It recomputes the
optimal cost and canonical path by dynamic programming and both rollout
paths by simulating each continuation token by token. Pass
`--group grid`, `--group extension` or
`--group stress` to run a single suite.

| Synthetic suite | Cases | Original rollout optimal | Dual optimal | Dual better / tied / worse |
| --- | ---: | ---: | ---: | ---: |
| Grid | 324 | 175 | 324 | 149 / 175 / 0 |
| Extension, seed 212317 | 512 | 346 | 506 | 165 / 342 / 5 |
| Stress, seed 910443 | 256 | 190 | 253 | 64 / 192 / 0 |

The five regressions against the original rollout are explicit Rust tests.
The stress suite includes paired durations between 12 and 50 ticks and
requests with up to eight tokens. Its largest dual gap to the optimum was
13.09%. The outcomes describe synthetic fixed-size instances. They do not
measure throughput, tail latency or service quality on a live decoder.
