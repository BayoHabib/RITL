"""Replay the fixed length-uncertainty experiment against an independent token DP."""

import argparse
import csv
import math
import random
import re
import statistics
import subprocess
from collections import defaultdict
from functools import lru_cache
from itertools import combinations
from pathlib import Path

from serving_study import PARAMETERS, scenarios

SEED = 910447
PAIRED_SEED = 910448
COUNT = 1024


def cases():
    seen = set()
    for i, (group, params) in enumerate(scenarios()):
        seen.add(params)
        yield group, i, params
    assert len(seen) == 4164
    for group, seed, low in (("new", SEED, 1), ("paired", PAIRED_SEED, 2)):
        rng = random.Random(seed)
        bounds = [(1, 9)] * 3 + [(1, 8), (low, 8), (low, 8), (1, 50), (12, 50)]
        for i in range(COUNT):
            while True:
                params = tuple(rng.randint(lo, hi) for lo, hi in bounds)
                if params not in seen:
                    seen.add(params)
                    yield group, i, params
                    break


def treatments(group, i, lengths):
    a, b, c = lengths
    if group == "paired":
        return {
            "minus_minus": (a, b - 1, c - 1),
            "plus_plus": (a, b + 1, c + 1),
            "minus_plus": (a, b - 1, c + 1),
            "plus_minus": (a, b + 1, c - 1),
        }
    if group != "new":
        return {"exact": lengths}
    half = tuple((x + 1) // 2 for x in lengths)
    twice = tuple(2 * x for x in lengths)
    return {
        "exact": lengths,
        "half": half,
        "double": twice,
        "asymmetric": (a, 2 * b, half[2]) if i % 2 else (a, half[1], 2 * c),
        "constant": (4, 4, 4),
    }


# A negative count denotes A before prefill. Zero always denotes completion.
def moves(state):
    active = [i for i, n in enumerate(state) if n > 0]
    if state[0] < 0 and len(active) < 2:
        yield ()
    yield from combinations(active, 1)
    yield from combinations(active, 2)


def advance(state, action, prefill, pair):
    if not action:
        return (-state[0], *state[1:]), prefill
    after = tuple(n - (i in action) for i, n in enumerate(state))
    return after, 20 if len(action) == 1 else pair


def oracle(weights, prefill, pair):
    # A single cache per physical case covers both real and hypothetical states.
    # The key includes A's total even before prefill.
    @lru_cache(None)
    def optimum(state):
        if not any(state):
            return 0, None
        live = sum(w for w, n in zip(weights, state) if n)
        candidates = []
        for action in moves(state):
            after, dt = advance(state, action, prefill, pair)
            candidates.append((live * dt + optimum(after)[0], action))
        return min(candidates)

    return optimum


def simulate(params, predicted, best, *, expand=False):
    weights, real, (prefill, pair) = params[:3], params[3:6], params[6:]
    state = (-real[0], *real[1:])
    budget = list(predicted)
    emitted = [0] * 3
    finish = [0] * 3
    trace = []
    elapsed = 0
    while any(state):
        view = []
        for i, n in enumerate(state):
            if n <= 0:
                view.append(-budget[i] if n < 0 else 0)
                continue
            # A second, offline-only policy extends its estimate on overrun.
            if expand and emitted[i] >= budget[i]:
                budget[i] = min(32, 2 * budget[i])
            view.append(max(1, budget[i] - emitted[i]))
        _, action = best(tuple(view))
        assert action in list(moves(state))
        after, dt = advance(state, action, prefill, pair)
        if not trace:
            first_cost = dt * sum(weights) + best(after)[0]
        trace.append(action)
        elapsed += dt
        for i in action:
            emitted[i] += 1
            if after[i] == 0:
                finish[i] = elapsed
        state = after
    assert tuple(emitted) == real and all(finish)
    score = sum(w * t for w, t in zip(weights, finish))
    return score, trace, finish, first_cost


def label(action):
    return "+".join("ABC"[i] for i in action) or "P"


def verify_cli(binary, params, expected, policy, predictions=None):
    weights, lengths, (prefill, pair) = params[:3], params[3:6], params[6:]
    cmd = [
        binary,
        "serving-lab-a",
        "--policy",
        policy,
        "--weights",
        ",".join(map(str, weights)),
        "--tokens",
        ",".join(map(str, lengths)),
        "--prefill-ticks",
        str(prefill),
        "--pair-ticks",
        str(pair),
    ]
    if predictions is not None:
        cmd.extend(["--estimates", ",".join(map(str, predictions))])
    out = subprocess.check_output(cmd, text=True, timeout=60)
    score, trace, finish, _ = expected
    assert out.count("SERVING POLICY RUN ") == 1
    if predictions is not None:
        assert "policy: EstimatedCompletion\n" in out
        assert f"estimated_tokens: {list(predictions)}\n" in out
        assert "optimality_claim: None\n" in out
    else:
        name = "BellmanOptimal" if policy == "optimal" else "CompletionOptimal"
        assert f"policy: {name}\n" in out
        assert "optimality_claim: ExactFiniteArena\n" in out
    actions = re.findall(r"^step (\d+): action=([^,]+),", out, re.MULTILINE)
    wanted = []
    for i, act in enumerate(trace):
        batch = "+".join(f"r{j}" for j in act)
        wanted.append((str(i), f"decode({batch})" if act else "prefill(r0)"))
    assert actions == wanted, (cmd, actions, wanted)
    assert f"weighted_completion_ticks: {score}\n" in out, cmd
    for i, t in enumerate(finish):
        assert f"completion: request=r{i},name={'ABC'[i]},ticks={t}\n" in out, cmd


def study(binary, group, i, params):
    lengths = params[3:6]
    best = oracle(params[:3], *params[6:])
    reference = simulate(params, lengths, best)
    optimal, path, done, _ = reference
    assert optimal == best((-lengths[0], *lengths[1:]))[0]
    # J2 already checked its completion solver against both Bellman oracles.
    known = "optimal" if group in ("new", "paired") else "completion-optimal"
    verify_cli(binary, params, reference, known)
    for mode, estimates in treatments(group, i, lengths).items():
        observed = simulate(params, estimates, best)
        verify_cli(binary, params, observed, "estimated-completion", estimates)
        score, trace, finish, first_cost = observed
        adaptive = simulate(params, estimates, best, expand=True)
        assert score >= first_cost >= optimal and adaptive[0] >= first_cost
        if mode == "exact":
            assert observed == reference == adaptive
        yield {
            "group": group,
            "index": i,
            "mode": mode,
            **dict(zip(PARAMETERS, params)),
            **dict(zip(("eA", "eB", "eC"), estimates)),
            "optimal": optimal,
            "estimated": score,
            "expand_python": adaptive[0],
            "regret_pct": 100 * (score - optimal) / optimal,
            "expand_regret_pct": 100 * (adaptive[0] - optimal) / optimal,
            "optimal_after_first": first_cost,
            "first": label(trace[0]),
            "best_first": label(path[0]),
            "finish_A": finish[0],
            "best_finish_A": done[0],
            "release": min(finish[1:]),
            "best_release": min(done[1:]),
            "trace": " ".join(map(label, trace)),
            "best_trace": " ".join(map(label, path)),
        }
    best.cache_clear()


def summarize(mode, rows):
    for column in ("regret_pct", "expand_regret_pct"):
        gaps = sorted(r[column] for r in rows)
        print(
            f"{mode} {column} n={len(rows)} optimal={gaps.count(0)} "
            f"mean={statistics.mean(gaps):.4f} p95={gaps[math.ceil(0.95 * len(rows)) - 1]:.4f} "
            f"max={gaps[-1]:.4f}"
        )
    print(
        "first differs",
        sum(r["first"] != r["best_first"] for r in rows),
        "strict first losses",
        sum(r["optimal_after_first"] > r["optimal"] for r in rows),
        "expand better/tied/worse",
        sum(r["expand_python"] < r["estimated"] for r in rows),
        sum(r["expand_python"] == r["estimated"] for r in rows),
        sum(r["expand_python"] > r["estimated"] for r in rows),
    )


def paired_summary(results):
    names = ("minus_minus", "plus_plus", "minus_plus", "plus_minus")
    differences = []
    for rows in zip(*(results[key] for key in names), strict=True):
        assert len({r["index"] for r in rows}) == 1
        same = sum(r["estimated"] for r in rows[:2])
        opposite = sum(r["estimated"] for r in rows[2:])
        differences.append(50 * (opposite - same) / rows[0]["optimal"])
    assert len(differences) == COUNT
    # Resample whole physical cases. Keep the four treatments together.
    rng = random.Random(910449)
    samples = sorted(
        statistics.fmean(rng.choices(differences, k=COUNT)) for _ in range(5000)
    )
    print("paired bootstrap p2.5/p97.5 (pp)", samples[124], samples[4874])
    print(
        "opposite minus aligned, mean pp",
        round(statistics.mean(differences), 5),
        "opposite better/tied/worse",
        sum(d < 0 for d in differences),
        differences.count(0),
        sum(d > 0 for d in differences),
    )
    for name, pair in (("aligned", names[:2]), ("opposite", names[2:])):
        summarize(name, results[pair[0]] + results[pair[1]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ritl"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument(
        "--section", choices=("all", "replay", "new", "paired"), default="all"
    )
    args = parser.parse_args()
    if not __debug__:
        raise SystemExit("Enable Python assertions for validation")
    binary = args.binary.resolve()
    results = defaultdict(list)
    writer = None
    with args.output.open("w", newline="", encoding="utf-8") as output:
        for group, i, params in cases():
            section = group if group in ("new", "paired") else "replay"
            if args.section not in ("all", section):
                continue
            for row in study(binary, group, i, params):
                if writer is None:
                    writer = csv.DictWriter(output, fieldnames=list(row))
                    writer.writeheader()
                writer.writerow(row)
                results["replay" if section == "replay" else row["mode"]].append(row)
            if (i + 1) % 256 == 0:
                print(group, i + 1, flush=True)
    for mode, rows in results.items():
        summarize(mode, rows)
    if "minus_minus" in results:
        paired_summary(results)


if __name__ == "__main__":
    main()
