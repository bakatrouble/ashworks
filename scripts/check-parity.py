#!/usr/bin/env python3
"""Zero-loss check between two fabricated parity reports.

Usage: check-parity.py [--subset] BASELINE CURRENT

BASELINE is the report of the last verified master; CURRENT is the report
under test. Fails (exit 1) when a case that `match`ed in BASELINE no longer
matches, when a BASELINE case is missing from CURRENT, or when either report
has duplicate ids. Gains and divergence-kind changes are printed but never
fail: the count alone (e.g. "373/497") can hide one gain plus one loss.

--subset (for tiered fabricated gates, see scripts/filter-areas.sh):
CURRENT may be a filtered-area report; BASELINE cases absent from CURRENT
are not failures (they were not run), but every case present in both is
judged exactly as above.

Run ids by `id`; reports are JSON lines with `id`/`status`/`kind` fields.

Ids listed in `tests/fabricated/known-divergences.tsv` are subtracted
before the loss/gain/kind-change checks (mirroring golden-harness, which
subtracts them before its strict gate) and reported separately.
Deliberate mismatches count as passes in the printed parity headline
(user decision, 2026-12-14): an allow-listed case counts toward the
match total regardless of its raw status. Raw report statuses are
unchanged and loss/gain detection still runs on raw statuses after
subtraction, so the flip can never mask a real regression; only
lead/user-authorized tsv entries flip counts (workers never
edit the tsv).
"""

import json
import sys
from pathlib import Path


def load(path):
    rows = {}
    dups = []
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            cid = row["id"]
            if cid in rows:
                dups.append(cid)
            rows[cid] = row
    return rows, dups


def load_allowlist():
    """Ids in tests/fabricated/known-divergences.tsv (`id<TAB>reason`).

    First line is the header; `#` comments and blank lines are ignored.
    A missing file yields an empty allow-list.
    """
    path = (
        Path(__file__).resolve().parent.parent
        / "tests"
        / "fabricated"
        / "known-divergences.tsv"
    )
    ids = set()
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError:
        return ids
    for line in lines[1:]:
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        ids.add(line.split("\t", 1)[0].strip())
    return ids


def show(title, ids):
    print(f"{title}: {len(ids)}")
    for cid in ids[:40]:
        print(f"  {cid}")
    if len(ids) > 40:
        print(f"  ... and {len(ids) - 40} more")


def main(argv):
    args = argv[1:]
    subset = False
    if args and args[0] == "--subset":
        subset = True
        args = args[1:]
    if len(args) != 2:
        print(__doc__)
        return 2
    baseline, base_dups = load(args[0])
    current, cur_dups = load(args[1])
    failed = False
    for label, dups in (("baseline", base_dups), ("current", cur_dups)):
        if dups:
            failed = True
            show(f"FAIL duplicate ids in {label}", sorted(set(dups)))

    allowlist = load_allowlist()
    exceptions = sorted(
        cid
        for cid in allowlist
        if (cid in baseline and baseline[cid].get("status") != "match")
        or (cid in current and current[cid].get("status") != "match")
    )
    losses = sorted(
        cid
        for cid, row in baseline.items()
        if row.get("status") == "match"
        and cid in current
        and current[cid].get("status") != "match"
        and cid not in allowlist
    )
    missing = sorted(cid for cid in baseline if cid not in current)
    gains = sorted(
        cid
        for cid in current
        if cid in baseline
        and baseline[cid].get("status") != "match"
        and current[cid].get("status") == "match"
        and cid not in allowlist
    )
    kind_changes = sorted(
        f"{cid}: {baseline[cid].get('kind', '')} -> {current[cid].get('kind', '')}"
        for cid in current
        if cid in baseline
        and baseline[cid].get("status") != "match"
        and current[cid].get("status") != "match"
        and baseline[cid].get("kind") != current[cid].get("kind")
        and cid not in allowlist
    )
    if losses:
        failed = True
        show("FAIL lost matches (baseline match, now diverging)", losses)
    if missing and not subset:
        failed = True
        show("FAIL cases missing from current report", missing)
    if subset:
        show("baseline cases not run (allowed by --subset)", missing)
    show("gains (baseline diverging, now match)", gains)
    show("kind changes (diverging both sides)", kind_changes)
    show(
        "known-diverging, allow-listed (subtracted from checks above)",
        exceptions,
    )
    base_match = sum(
        1
        for cid, r in baseline.items()
        if r.get("status") == "match" or cid in allowlist
    )
    cur_match = sum(
        1
        for cid, r in current.items()
        if r.get("status") == "match" or cid in allowlist
    )
    print(
        f"parity: baseline {base_match}/{len(baseline)} "
        f"current {cur_match}/{len(current)}"
    )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
