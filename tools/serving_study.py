"""Run the frozen serving study, including the J1 holdout and the offline third tail."""

import argparse
import csv
import random
import statistics
from pathlib import Path

from serving_validate import cases, check

PARAMETERS = ["wA", "wB", "wC", "nA", "nB", "nC", "prefill", "pair"]


def scenarios():
    seen = set()
    for group in ("grid", "extension", "stress"):
        for wa, p, d, b, c, a, wb, wc in cases(group):
            params = wa, wb, wc, a, b, c, p, d
            assert params not in seen
            seen.add(params)
            yield group, params
    for group, seed, count in (
        ("holdout", 910444, 512),
        ("fresh", 910445, 2048),
        ("control", 910446, 512),
    ):
        rng = random.Random(seed)
        draw = rng.randint
        while count:
            if group == "control":
                # Low urgency A and short C compete with a heavy, longer B.
                wb, wc, a, b = draw(8, 16), draw(1, 2), draw(1, 8), draw(3, 8)
                params = 1, wb, wc, a, b, draw(1, b - 1), draw(1, 50), draw(21, 50)
            else:
                params = tuple(draw(1, m) for m in (9, 9, 9, 8, 8, 8, 50)) + (
                    draw(12, 50),
                )
            if params not in seen:
                seen.add(params)
                count -= 1
                yield group, params


def summarize(group, rows):
    print(group, len(rows), flush=True)
    for key in (
        "FcfsOneStepRollout",
        "DualRollout",
        "shortest_then_weighted",
        "third_python",
        "CompletionOptimal",
    ):
        gaps = [100 * (r[key] / r["BellmanOptimal"] - 1) for r in rows]
        better = sum(r[key] < r["DualRollout"] for r in rows)
        worse = sum(r[key] > r["DualRollout"] for r in rows)
        print(
            f"  {key}: optimal {gaps.count(0)}, better/worse vs dual {better}/{worse}, "
            f"mean/max gap {statistics.mean(gaps):.5f}%/{max(gaps):.5f}%",
            flush=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ritl"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        raise SystemExit("Enable Python assertions for validation")
    rows = []
    with args.output.open("w", newline="", encoding="utf-8") as f:
        for group, params in scenarios():
            if rows and rows[-1]["group"] != group:
                summarize(rows[-1]["group"], rows)
                rows.clear()
                f.flush()
            wa, wb, wc, a, b, c, p, d = params
            results = check(
                args.binary.resolve(), (wa, p, d, b, c, a, wb, wc), study=True
            )
            row = {"group": group, **dict(zip(PARAMETERS, params)), **results}
            if f.tell() == 0:
                writer = csv.DictWriter(f, fieldnames=list(row))
                writer.writeheader()
            writer.writerow(row)
            rows.append(row)
        summarize(group, rows)


if __name__ == "__main__":
    main()
