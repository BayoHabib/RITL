"""Reproduce the finite serving experiments with a release CLI. Standard library only."""

from __future__ import annotations
import argparse
import csv
from functools import lru_cache
from fractions import Fraction
from itertools import combinations, product
from pathlib import Path
import random
import re
import subprocess

POLICIES = [
    "Fcfs",
    "GradientPressure",
    "FcfsOneStepRollout",
    "BellmanOptimal",
    "DualRollout",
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
    else:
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

    def tail(s, weighted):
        cost = 0
        while any(s):
            if weighted:

                def priority(act):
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
            return 0
        return min(
            charge(s, t) + exact(nxt) for nxt, t in (take(s, u) for u in moves(s))
        )

    def rollout(dual):
        path = []
        s = initial
        while any(s):
            options = []
            for act in moves(s):
                nxt, t = take(s, act)
                v = tail(nxt, False)
                if dual:
                    v = min(v, tail(nxt, True))
                options.append((charge(s, t) + v, act, nxt))
            _, chosen, s = min(options)
            path.append(chosen)
        return path

    def verify(path, score):
        # Reconstruct from completion times instead of accumulated unfinished weights.
        elapsed = 0
        s = initial
        total = 0
        for act in path:
            assert act in list(moves(s)), (row, s, act)
            nxt, dt = take(s, act)
            elapsed += dt
            total += elapsed * sum(weight[j] for j in range(3) if s[j] and not nxt[j])
            s = nxt
        assert not any(s) and score == total, (row, s, total, score)

    return exact(initial), rollout(False), rollout(True), verify


def check(binary, row):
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
    optimum, base, dual, verify = reference(row)
    scores = {}
    for section in out.split("SERVING POLICY RUN ")[1:]:
        policy = re.search(r"^policy: (.+)", section, re.M)[1]
        score = int(re.search(r"weighted_completion_ticks: (\d+)", section)[1])
        actions = re.findall(r"step \d+: action=([^,]+)", section)
        path = [
            ()
            if label == "prefill(r0)"
            else tuple(map(int, re.findall(r"r(\d+)", label)))
            for label in actions
        ]
        verify(path, score)
        if policy == "FcfsOneStepRollout":
            assert path == base, (row, path, base)
        if policy == "DualRollout":
            assert path == dual, (row, path, dual)
        scores[policy] = score
    assert list(scores) == POLICIES, row
    assert scores["BellmanOptimal"] == optimum == min(scores.values()), (
        row,
        scores,
        optimum,
    )
    assert max(scores["DualRollout"], scores["FcfsOneStepRollout"]) <= scores["Fcfs"], (
        row,
        scores,
    )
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
                        POLICIES, [sum(s[i] == s[3] for s in results) for i in range(5)]
                    )
                ),
                "dual worse than rollout",
                sum(s[4] > s[2] for s in results),
                flush=True,
            )


if __name__ == "__main__":
    main()
