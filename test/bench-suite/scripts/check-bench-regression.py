#!/usr/bin/env python3
"""Compare criterion bench medians against the recorded baseline.

Reads criterion 0.8 output (`<criterion-dir>/**/new/estimates.json`,
median point estimate in ns, bench id from the sibling
`benchmark.json` `full_id`) and fails when any bench in
`crates/bench-suite/baseline.tsv` regressed by more than the threshold
percentage. One global threshold (default +100%, i.e. 2x the baseline
median), no per-bench rules. The default sits above the run-to-run
noise measured on the baseline recording host (identical back-to-back
subset runs swung individual medians by up to +55% under load); lower
it only with same-host evidence that the CI runner is quieter.

Usage:
  check-bench-regression.py [--baseline PATH] [--criterion-dir PATH]
                            [--threshold-pct PCT]
  check-bench-regression.py --write-baseline [--note TEXT] ...

Exit codes: 0 = within threshold, 1 = regression (or a baseline bench
missing from the current run), 2 = no usable bench data / bad input.
"""

import argparse
import datetime
import json
import os
import platform
import sys
from pathlib import Path

ESTIMATE_NAMES = ("estimates.json", "estimate.json")


def load_current(criterion_dir: Path) -> dict:
    """Map bench id -> median ns from every `new/` estimates file."""
    out = {}
    if not criterion_dir.is_dir():
        return out
    est_paths = []
    for name in ESTIMATE_NAMES:
        est_paths += sorted(criterion_dir.rglob(f"new/{name}"))
    for est_path in est_paths:
        try:
            est = json.loads(est_path.read_text(encoding="utf-8"))
            median = float(est["median"]["point_estimate"])
        except (OSError, ValueError, KeyError, TypeError):
            continue
        bench_id = None
        bench_path = est_path.parent / "benchmark.json"
        try:
            bench_id = json.loads(bench_path.read_text(encoding="utf-8"))["full_id"]
        except (OSError, ValueError, KeyError, TypeError):
            rel = est_path.parent.parent.relative_to(criterion_dir)
            bench_id = str(rel)
        out[bench_id] = median
    return out


def load_baseline(path: Path) -> dict:
    """Map bench id -> median ns from the TSV baseline (`#` = comment)."""
    out = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 2:
            raise ValueError(f"malformed baseline line (want 2 TSV fields): {line!r}")
        out[parts[0]] = float(parts[1])
    return out


def write_baseline(path: Path, current: dict, note: str) -> None:
    today = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    host = f"{platform.node()} {platform.machine()} {platform.system()}"
    lines = [
        "# bench-suite CI regression baseline (median ns per bench).",
        f"# recorded: {today}",
        f"# host: {host}",
        f"# invocation: {note}",
        "# Regenerate with check-bench-regression.py --write-baseline;",
        "# compare with the same script (default mode). See",
        "# docs/workflow/benchmarks.md (CI regression gate).",
        "# bench\tmedian_ns",
    ]
    for bench_id in sorted(current):
        lines.append(f"{bench_id}\t{current[bench_id]:.1f}")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def fmt_ns(ns: float) -> str:
    if ns >= 1_000_000:
        return f"{ns / 1_000_000:.2f} ms"
    if ns >= 1_000:
        return f"{ns / 1_000:.2f} µs"
    return f"{ns:.1f} ns"


def main(argv=None) -> int:
    script_dir = Path(__file__).resolve().parent
    default_baseline = script_dir.parent / "baseline.tsv"
    default_target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, default=default_baseline)
    parser.add_argument("--criterion-dir", type=Path, default=default_target / "criterion")
    parser.add_argument("--threshold-pct", type=float, default=100.0)
    parser.add_argument("--write-baseline", action="store_true")
    parser.add_argument("--note", default="", help="invocation recorded in the baseline header")
    args = parser.parse_args(argv)

    current = load_current(args.criterion_dir)
    if not current:
        print(f"error: no criterion estimates under {args.criterion_dir}", file=sys.stderr)
        return 2

    if args.write_baseline:
        write_baseline(args.baseline, current, args.note)
        print(f"wrote {len(current)} benches to {args.baseline}")
        return 0

    try:
        baseline = load_baseline(args.baseline)
    except (OSError, ValueError) as exc:
        print(f"error: cannot read baseline {args.baseline}: {exc}", file=sys.stderr)
        return 2
    if not baseline:
        print(f"error: baseline {args.baseline} has no rows", file=sys.stderr)
        return 2

    failures = []
    print(f"{'bench':<52} {'baseline':>10} {'current':>10} {'delta':>8}")
    for bench_id in sorted(baseline):
        base = baseline[bench_id]
        if bench_id not in current:
            failures.append(f"{bench_id}: MISSING from current run")
            print(f"{bench_id:<52} {fmt_ns(base):>10} {'--':>10} {'missing':>8}")
            continue
        cur = current[bench_id]
        delta_pct = (cur - base) / base * 100.0 if base > 0 else 0.0
        mark = ""
        if delta_pct > args.threshold_pct:
            mark = " REGRESSED"
            failures.append(f"{bench_id}: +{delta_pct:.1f}% ({fmt_ns(base)} -> {fmt_ns(cur)})")
        print(f"{bench_id:<52} {fmt_ns(base):>10} {fmt_ns(cur):>10} {delta_pct:>+7.1f}%{mark}")

    for bench_id in sorted(set(current) - set(baseline)):
        print(f"note: {bench_id} not in baseline (new bench; re-record to include)")

    if failures:
        print(f"\nFAIL: {len(failures)} bench(es) beyond +{args.threshold_pct:.1f}%:")
        for failure in failures:
            print(f"  {failure}")
        return 1
    print(f"\nOK: all {len(baseline)} baseline benches within +{args.threshold_pct:.1f}%")
    return 0


if __name__ == "__main__":
    sys.exit(main())
