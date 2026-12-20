"""Reproduce the finite serving experiments with a release CLI. Standard library only."""

from __future__ import annotations

import argparse
import csv
import random
import re
import subprocess
from fractions import Fraction
from functools import lru_cache
from itertools import combinations, product
from pathlib import Path

POLICIES = [
    "Fcfs",
    "GradientPressure",
    "FcfsOneStepRollout",
    "BellmanOptimal",
    "DualRollout",
    "CompletionOptimal",
]


def cases(group):
    # A weight, A prefill, pair, B tokens, C tokens, A tokens, B weight, C weight.
    if group == "grid":
        for row in product(
            range(1, 5), (3, 10, 20), (24, 30, 36), range(1, 4), range(1, 4)
        ):
            yield (*row, 1, 1, 1)
    elif group == "extension":
        rng = random.Random(212317)
        for _ in range(512):
            yield tuple(
                rng.randint(a, b)
                for a, b in [
                    (1, 5),
                    (1, 30),
                    (21, 39),
                    (1, 4),
                    (1, 4),
                    (2, 4),
                    (1, 4),
                    (1, 4),
                ]
            )
    elif group == "stress":
        rng = random.Random(910443)
        for _ in range(256):
            yield tuple(
                rng.randint(a, b)
                for a, b in [
                    (1, 9),
                    (1, 50),
                    (12, 50),
                    (1, 8),
                    (1, 8),
                    (1, 8),
                    (1, 9),
                    (1, 9),
                ]
            )

    else:
        raise ValueError(group)


def reference(row):
    wa, p, d, b, c, a, wb, wc = row
    weight = (wa, wb, wc)
    initial = (-1, b, c)

    def moves(s):
        live = [i for i, x in enumerate(s) if x > 0]
        if s[0] < 0 and len(live) < 2:
            yield ()
        for k in [1, 2]:
            yield from combinations(live, k)

    def take(s, act):
        if not act:
            return (a, *s[1:]), p
        return tuple(x - int(i in act) for i, x in enumerate(s)), (
            d if len(act) == 2 else 20
        )

    def charge(s, dt):
        return dt * sum(w for w, x in zip(weight, s) if x)

    def tail(s, mode):
        cost = 0
        while any(s):
            if mode == "free" and s[0] < 0 and min(s[1:]) > 0:
                action = (min((1, 2), key=lambda j: (s[j], j)),)
            elif mode != "fcfs":

                def priority(act, s=s):
                    j = act[0] if act else 0
                    return Fraction(s[j] * 20 if act else p + 20 * a, weight[j]), j

                action = min((u for u in moves(s) if len(u) < 2), key=priority)
            else:
                action = tuple(j for j, x in enumerate(s) if x > 0)
            nxt, dt = take(s, action)
            cost += charge(s, dt)
            s = nxt
        return cost

    @lru_cache(None)
    def exact(s):
        if not any(s):
            return 0, None
        return min(
            (charge(s, dt) + exact(nxt)[0], act)
            for act in moves(s)
            for nxt, dt in [take(s, act)]
        )

    def rollout(*modes):
        path = []
        s = initial
        while any(s):
            options = []
            for act in moves(s):
                nxt, dt = take(s, act)
                v = min(tail(nxt, mode) for mode in modes)
                options.append((charge(s, dt) + v, act, nxt))
            score, chosen, s = min(options)
            if not path:
                projection = score
            path.append(chosen)
        return path, projection

    def replay(path):
        # Independently sum weighted finish times, including simultaneous releases.
        elapsed = 0
        s = initial
        finish = {}
        for act in path:
            assert act in list(moves(s)), (row, s, act)
            nxt, dt = take(s, act)
            elapsed += dt
            for j in range(3):
                if s[j] and not nxt[j]:
                    finish[j] = elapsed
            s = nxt
        assert not any(s), (row, s)
        return sum(weight[j] * finish[j] for j in range(3)), finish

    optimum = exact(initial)[0]
    path = []
    s = initial
    while any(s):
        action = exact(s)[1]
        path.append(action)
        s, _ = take(s, action)
    base, _ = rollout("fcfs")
    dual, projection = rollout("fcfs", "ratio")
    expected = {
        "FcfsOneStepRollout": base,
        "DualRollout": dual,
        "BellmanOptimal": path,
        "CompletionOptimal": path,
    }

    def diagnostics():
        trial, _ = rollout("fcfs", "ratio", "free")
        score, _ = replay(trial)
        assert score >= optimum
        nxt, dt = take(initial, dual[0])
        details = {
            "third_python": score,
            "shortest_then_weighted": tail(initial, "free"),
            "dual_first_projection": projection,
            "optimal_after_dual_first": charge(initial, dt) + exact(nxt)[0],
        }
        for name, actions in (("dual", dual), ("optimal", path)):
            _, finish = replay(actions)
            details[name + "_first"] = "+".join("ABC"[i] for i in actions[0])
            details[name + "_release"] = min(finish[1], finish[2])
            details[name + "_finish_A"] = finish[0]
        return details

    return optimum, expected, replay, diagnostics


def check(binary, row, *, study=False):
    wa, p, d, b, c, a, wb, wc = row
    cmd = [
        binary,
        "serving-lab-a",
        "--policy",
        "all",
        "--weights",
        f"{wa},{wb},{wc}",
        "--tokens",
        f"{a},{b},{c}",
        "--prefill-ticks",
        str(p),
        "--pair-ticks",
        str(d),
    ]
    out = subprocess.check_output(cmd, text=True, timeout=60)
    optimum, expected, replay, diagnostics = reference(row)
    scores = {}
    for section in out.split("SERVING POLICY RUN ")[1:]:
        policy = re.search(r"^policy: (.+)", section, re.MULTILINE)[1]
        score = int(re.search(r"weighted_completion_ticks: (\d+)", section)[1])
        actions = re.findall(r"step \d+: action=([^,]+)", section)
        path = [
            ()
            if label == "prefill(r0)"
            else tuple(map(int, re.findall(r"r(\d+)", label)))
            for label in actions
        ]
        total, finish = replay(path)
        assert total == score, (row, policy, total, score)
        reported = re.findall(
            r"^completion: request=r(\d+),name=.,ticks=(\d+)$", section, re.MULTILINE
        )
        assert [(int(i), int(t)) for i, t in reported] == sorted(finish.items()), (
            row,
            policy,
        )
        assert policy not in scores, (row, policy)
        if policy in expected:
            assert path == expected[policy], (row, policy, path, expected[policy])
        scores[policy] = score
    assert list(scores) == POLICIES, row
    assert (
        scores["CompletionOptimal"]
        == scores["BellmanOptimal"]
        == optimum
        == min(scores.values())
    ), (
        row,
        scores,
        optimum,
    )
    assert max(scores["DualRollout"], scores["FcfsOneStepRollout"]) <= scores["Fcfs"], (
        row,
        scores,
    )
    if study:
        return {**scores, **diagnostics()}
    return list(scores.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ritl"))
    parser.add_argument(
        "--group", choices=["grid", "extension", "stress", "all"], default="all"
    )
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        raise SystemExit("Enable Python assertions for validation")
    with args.output.open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f)
        writer.writerow(
            ["group", "wA", "wB", "wC", "nA", "nB", "nC", "prefill", "pair", *POLICIES]
        )
        for group in (
            ["grid", "extension", "stress"] if args.group == "all" else [args.group]
        ):
            results = []
            for row in cases(group):
                wa, p, d, b, c, a, wb, wc = row
                scores = check(args.binary.resolve(), row)
                results.append(scores)
                writer.writerow([group, wa, wb, wc, a, b, c, p, d, *scores])
            f.flush()
            print(
                group,
                len(results),
                dict(
                    zip(
                        POLICIES,
                        [
                            sum(s[i] == s[3] for s in results)
                            for i in range(len(POLICIES))
                        ],
                    )
                ),
                "dual worse than rollout",
                sum(s[4] > s[2] for s in results),
                flush=True,
            )


if __name__ == "__main__":
    main()
