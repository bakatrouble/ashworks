#!/usr/bin/env python3
"""Audit unit tests for unnecessary / verbose / duplicated coverage.

Scope: `crates/*/tests/unit/**/*.rs` only. Snapshot/golden tests are
skipped by design (marker words: snapshot/blessed/golden/BLESS/check() —
the blessed-output comparison mechanism is the repo's stated testing
pattern, not a quality defect).

Pipeline:
1. Enumerate `#[test]` functions with body spans.
2. Deterministic signals per test: body lines, assertion count,
   exact-long-string assertions, duplicate clusters (token Jaccard
   >= 0.7 over literal-stripped bodies, union-find), and mergeable
   clusters (same file, shared specific callees, Jaccard in
   [--merge-min, 0.7): same skeleton/setup with complementary
   inputs/asserts -- candidates for one table-driven test).
3. Flag tests that are long (>70 lines), assert-heavy (>12 asserts),
   exact-string-heavy (>=3), inside a duplicate cluster, or inside a
   mergeable cluster.
4. `jev score` per flagged test (focused -> unnecessary) and `jev
   choice` per duplicate cluster (redundant vs distinct) and per
   mergeable cluster (mergeable vs distinct). Results cache
   by snippet hash in `target/jev-test-quality-cache.jsonl`.

Jev verdicts are review leads, not proof — snapshot-style asserts that
are justified by the repository's golden-testing conventions will still
score verbose; confirm before deleting anything.

Usage:
  scripts/test_quality.py --dry-run
  scripts/test_quality.py --workers 8 --out ~/tmp/test-quality.jsonl
(run with system python3; jev must be on PATH and authenticated)
"""

import argparse
import concurrent.futures
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CACHE = ROOT / "target" / "jev-test-quality-cache.jsonl"
SKIP_WORDS = ("snapshot", "blessed", "golden", "BLESS", ".expected.")
CHECK_RE = re.compile(r'\bcheck\s*\(')
FN_RE = re.compile(r'^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)')
MAX_SNIPPET = 2000

QUESTION_SCORE = (
    "Is this Rust unit test focused on one behaviour with rule-derived "
    "assertions, or is it unnecessary, excessively verbose, or duplicative "
    "of coverage another test provides? Tests asserting exact long output "
    "strings for incidental formatting, or re-asserting the same behaviour "
    "as a sibling test, score high; wide integration-style tests whose "
    "assertions each pin a distinct behaviour score low."
)
LEVELS = [
    "Focused: asserts pin one behaviour, expectations rule-derived",
    "Verbose but justified: long/wide, but each assertion pins a distinct behaviour",
    "Excessive: asserts incidental exact output or duplicates sibling coverage",
    "Unnecessary: redundant with other tests, or asserts trivia that cannot meaningfully fail",
]
QUESTION_DUP = (
    "Do these two Rust unit tests assert the same behaviour redundantly "
    "(one could replace the other), or do they pin distinct behaviours "
    "despite similar shape?"
)
DUP_OPTIONS = {
    "redundant": "Redundant: same behaviour asserted twice; one test could be deleted or merged",
    "distinct": "Distinct: similar shape but different behaviour/edge pinned",
}
QUESTION_MERGE = (
    "Could these two Rust unit tests be merged into one table-driven test "
    "(same setup/shape calling the same code, complementary inputs or "
    "assertions), or do they pin distinct behaviours that should stay "
    "separate tests?"
)
MERGE_OPTIONS = {
    "mergeable": "Mergeable: same setup/shape over shared callees with complementary cases; one table-driven test could replace both",
    "distinct": "Distinct: shared callees/shape but different behaviours; merging would lose clarity",
}
MERGE_MIN_SIM = 0.35
MERGE_MAX_SIM = 0.7  # exclusive: >= 0.7 is a duplicate cluster
CALL_RE = re.compile(r'(?<![A-Za-z0-9_.:])([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)\s*\(')
NOT_CALLABLE = {"if", "while", "for", "match", "return", "fn", "let", "else"}


def callees_of(body):
    """Free-function callees in `body` (literals/comments stripped).

    Method calls (`x.foo(`) and macros (`assert_eq!(`) do not count.
    """
    t = re.sub(r'"(?:\\.|[^"\\])*"', ' STR ', body)
    t = re.sub(r"'(?:\\.|[^'\\])'", ' CHR ', t)
    t = re.sub(r'//[^\n]*', '', t)
    return {m.split("::")[-1] for m in CALL_RE.findall(t)
            if m.split("::")[-1] not in NOT_CALLABLE}


def char_literal_end(line, start):
    """Index of the closing quote of a Rust char literal at `start`, else None.

    A single quote in a signature is usually a lifetime (`&'a`, `<'static>`),
    not a char literal. Treating it as an opening quote swallows the whole
    function body and every following function until another quote appears.
    """
    if start + 1 >= len(line):
        return None
    i = start + 1
    if line[i] == "\\":
        i += 1
        if i >= len(line):
            return None
        if line[i] == "u" and i + 1 < len(line) and line[i + 1] == "{":
            close = line.find("}", i + 2)
            if close < 0:
                return None
            i = close + 1
        else:
            i += 1
    else:
        i += 1
    return i if i < len(line) and line[i] == "'" else None


def brace_span(lines, start):
    depth = 0
    opened = False
    in_str = None
    in_block = False
    i = start
    while i < len(lines):
        line = lines[i]
        j = 0
        while j < len(line):
            ch = line[j]
            nxt = line[j + 1] if j + 1 < len(line) else ""
            if in_block:
                if ch == "*" and nxt == "/":
                    in_block = False
                    j += 1
            elif in_str:
                if ch == "\\":
                    j += 1
                elif ch == in_str:
                    in_str = None
            elif ch == "/" and nxt == "*":
                in_block = True
                j += 1
            elif ch == "/" and nxt == "/":
                break
            elif ch == '"':
                in_str = ch
            elif ch == "'":
                end_quote = char_literal_end(line, j)
                if end_quote is not None:
                    j = end_quote
            elif ch == "{":
                depth += 1
                opened = True
            elif ch == "}":
                depth -= 1
                if opened and depth == 0:
                    return i
            j += 1
        i += 1
    return len(lines) - 1


def test_functions(path):
    lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
    out = []
    i = 0
    while i < len(lines):
        if lines[i].strip() == "#[test]":
            j = i + 1
            while j < len(lines) and not FN_RE.match(lines[j]):
                j += 1
            if j >= len(lines):
                break
            name = FN_RE.match(lines[j]).group(1)
            end = brace_span(lines, j)
            body = lines[j:end + 1]
            text = "".join(body)
            low = text.lower()
            skipped = any(w.lower() in low for w in SKIP_WORDS) or CHECK_RE.search(text)
            asserts = sum(l.count("assert") for l in body)
            exact = 0
            for l in body:
                if "assert" in l:
                    for m in re.finditer(r'"[^"\n]{30,}"', l):
                        exact += 1
            out.append({
                "file": str(path.relative_to(ROOT)),
                "line": j + 1,
                "name": name,
                "lines": len(body),
                "asserts": asserts,
                "exact_string_asserts": exact,
                "skipped_snapshot": skipped,
                "snippet": text[:MAX_SNIPPET],
                "body": text,
                "callees": callees_of(text),
            })
            i = end + 1
        else:
            i += 1
    return out


def norm_tokens(body):
    t = re.sub(r'"(?:\\.|[^"\\])*"', ' STR ', body)
    t = re.sub(r"'(?:\\.|[^'\\])'", ' CHR ', t)
    t = re.sub(r'//[^\n]*', '', t)
    t = re.sub(r'\d+', ' N ', t)
    return {w for w in re.findall(r'[A-Za-z][A-Za-z0-9]*', t) if len(w) >= 3}


def duplicate_clusters(fns):
    parent = list(range(len(fns)))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    toks = [norm_tokens(f["body"]) for f in fns]
    sims = {}
    for a in range(len(fns)):
        for b in range(a + 1, len(fns)):
            if not toks[a] or not toks[b]:
                continue
            inter = len(toks[a] & toks[b])
            union = len(toks[a] | toks[b])
            sim = inter / union if union else 0.0
            if sim >= 0.7:
                sims[(a, b)] = sim
                ra, rb = find(a), find(b)
                if ra != rb:
                    parent[rb] = ra
    groups = {}
    for idx in range(len(fns)):
        groups.setdefault(find(idx), []).append(idx)
    clusters = []
    for members in groups.values():
        if len(members) < 2:
            continue
        best = max((sims.get((a, b), 0.0) for a in members for b in members if a < b), default=0.0)
        clusters.append({"members": members, "similarity": best})
    return clusters


def mergeable_clusters(fns, min_sim=MERGE_MIN_SIM):
    """Same-file tests that could merge into one table-driven test.

    A pair qualifies when: same file, both assert, body lengths within
    3x, at least one shared *specific* callee (callees used by more
    than a quarter of all tests are generic plumbing, not a shared
    skeleton), and token Jaccard in [min_sim, MERGE_MAX_SIM) -- below
    the duplicate band, so the pair shares setup/shape but pins
    complementary inputs/asserts rather than the same behaviour.
    """
    if not fns:
        return []
    freq = {}
    for f in fns:
        for c in f.get("callees", ()):
            freq[c] = freq.get(c, 0) + 1
    generic = {c for c, n in freq.items() if n > max(10, len(fns) // 4)}
    toks = [norm_tokens(f["body"]) for f in fns]
    by_file = {}
    for idx, f in enumerate(fns):
        by_file.setdefault(f["file"], []).append(idx)
    parent = list(range(len(fns)))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    pairs = []
    for idxs in by_file.values():
        for ia, a in enumerate(idxs):
            for b in idxs[ia + 1:]:
                if fns[a]["asserts"] < 1 or fns[b]["asserts"] < 1:
                    continue
                la, lb = fns[a]["lines"], fns[b]["lines"]
                if min(la, lb) < 3 or max(la, lb) > 3 * min(la, lb):
                    continue
                shared = (fns[a].get("callees", set()) & fns[b].get("callees", set())) - generic
                if not shared or not toks[a] or not toks[b]:
                    continue
                sim = len(toks[a] & toks[b]) / len(toks[a] | toks[b])
                if min_sim <= sim < MERGE_MAX_SIM:
                    pairs.append((a, b, sim, sorted(shared)))
                    ra, rb = find(a), find(b)
                    if ra != rb:
                        parent[rb] = ra
    groups = {}
    for idx in range(len(fns)):
        groups.setdefault(find(idx), []).append(idx)
    clusters = []
    for members in groups.values():
        if len(members) < 2:
            continue
        member_pairs = [p for p in pairs if p[0] in members and p[1] in members]
        shared_all = sorted({c for _, _, _, cs in member_pairs for c in cs})
        clusters.append({
            "members": members,
            "similarity": max((s for _, _, s, _ in member_pairs), default=0.0),
            "shared_callees": shared_all,
        })
    return clusters


def jev_call(args, retries=3):
    last = None
    for attempt in range(retries):
        try:
            proc = subprocess.run(args, capture_output=True, text=True, timeout=180)
        except (OSError, subprocess.TimeoutExpired) as exc:
            return None, f"jev invocation failed: {exc}"
        if proc.returncode == 0:
            return proc.stdout, None
        last = (proc.returncode, proc.stderr.strip()[-300:])
        if proc.returncode == 4 and attempt < retries - 1:
            time.sleep(2 * (attempt + 1))
            continue
        return None, f"jev exit {proc.returncode}: {proc.stderr.strip()[-300:]}"
    return None, f"jev retryable failure persisted: {last}"


def jev_score(snippet):
    cmd = ["jev", "score", "-q", QUESTION_SCORE, "-s", snippet]
    for level in LEVELS:
        cmd += ["-l", level]
    cmd += ["--value"]
    out, err = jev_call(cmd)
    if err:
        return None, err
    try:
        return float(out.strip()), None
    except ValueError:
        return None, f"unparsable jev output: {out!r}"


def jev_choice_dups(a, b, question=QUESTION_DUP, options=DUP_OPTIONS):
    state = f"TEST A ({a['file']}:{a['line']} fn {a['name']}):\n{a['snippet'][:1000]}\n\nTEST B ({b['file']}:{b['line']} fn {b['name']}):\n{b['snippet'][:1000]}"
    cmd = ["jev", "choice", "-q", question, "-s", state]
    for key, desc in options.items():
        cmd += ["-o", f"{key}={desc}"]
    out, err = jev_call(cmd)
    if err:
        return None, None, err
    try:
        answer = json.loads(out)["answers"]["answer"]
        return answer["choice"], answer.get("confidence"), None
    except (ValueError, KeyError, TypeError) as exc:
        return None, None, f"unparsable jev output: {exc}"


def verdict_for(score):
    if score >= 2.5:
        return "unnecessary"
    if score >= 1.5:
        return "excessive"
    if score >= 0.5:
        return "verbose"
    return "focused"


def load_cache(path):
    cache = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            cache[("score", row.get("hash"))] = row
            if row.get("kind") == "dup":
                cache[("dup", row.get("hash"))] = row
            if row.get("kind") == "merge":
                cache[("merge", row.get("hash"))] = row
    return cache


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dry-run", action="store_true", help="list flagged tests/clusters, no jev calls")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--merge-min", type=float, default=MERGE_MIN_SIM,
                        help="minimum token Jaccard for mergeable clusters (upper bound is the 0.7 duplicate band)")
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, default=None)
    args = parser.parse_args(argv)

    fns = []
    for path in sorted((ROOT / "crates").rglob("tests/unit/**/*.rs")):
        rel = path.relative_to(ROOT)
        if "crates" not in rel.parts or "tests" not in rel.parts:
            continue
        fns.extend(test_functions(path))
    active = [f for f in fns if not f["skipped_snapshot"]]
    skipped = [f for f in fns if f["skipped_snapshot"]]
    clusters = duplicate_clusters(active)
    in_cluster = {}
    for ci, cluster in enumerate(clusters):
        for m in cluster["members"]:
            in_cluster[m] = ci
    merge_clusters = mergeable_clusters(active, args.merge_min)
    in_merge = {}
    for mi, cluster in enumerate(merge_clusters):
        for m in cluster["members"]:
            in_merge[m] = mi
    flagged = []
    for idx, f in enumerate(active):
        reasons = []
        if f["lines"] > 70:
            reasons.append("long")
        if f["asserts"] > 12:
            reasons.append("assert-heavy")
        if f["exact_string_asserts"] >= 3:
            reasons.append("exact-strings")
        if idx in in_cluster:
            reasons.append(f"dup-cluster-{in_cluster[idx]}")
        if idx in in_merge:
            reasons.append(f"mergeable-{in_merge[idx]}")
        if reasons:
            f = {**f, "reasons": reasons, "dup_cluster": in_cluster.get(idx),
                 "merge_cluster": in_merge.get(idx)}
            flagged.append(f)
    print(f"unit test fns: {len(fns)} (snapshot/golden skipped: {len(skipped)}), "
          f"flagged: {len(flagged)}, duplicate clusters: {len(clusters)}, "
          f"mergeable clusters: {len(merge_clusters)}", file=sys.stderr)

    if args.dry_run:
        for f in flagged:
            print(f"{f['file']}:{f['line']} fn={f['name']} lines={f['lines']} asserts={f['asserts']} "
                  f"exact={f['exact_string_asserts']} [{','.join(f['reasons'])}]")
        for ci, cluster in enumerate(clusters):
            names = ", ".join(f"{active[m]['file']}:{active[m]['line']} {active[m]['name']}" for m in cluster["members"])
            print(f"CLUSTER {ci} sim={cluster['similarity']:.2f}: {names}")
        for mi, cluster in enumerate(merge_clusters):
            names = ", ".join(f"{active[m]['file']}:{active[m]['line']} {active[m]['name']}" for m in cluster["members"])
            print(f"MERGE {mi} sim={cluster['similarity']:.2f} "
                  f"shared={','.join(cluster['shared_callees'])}: {names}")
        return 0

    cache = load_cache(args.cache)
    selected = flagged if args.limit is None else flagged[: args.limit]
    todo, results = [], []
    for f in selected:
        digest = hashlib.sha256(f["snippet"].encode()).hexdigest()
        hit = cache.get(("score", digest))
        if hit:
            results.append({**public(f), "hash": digest, "score": hit.get("score"),
                            "verdict": hit.get("verdict", "focused"), "cached": True})
        else:
            todo.append((digest, f))
    errors = 0
    new_rows = []
    if todo:
        print(f"scoring {len(todo)} flagged tests via jev...", file=sys.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
            futures = {pool.submit(jev_score, f["snippet"]): (d, f) for d, f in todo}
            for future in concurrent.futures.as_completed(futures):
                digest, f = futures[future]
                score, err = future.result()
                if err:
                    errors += 1
                    print(f"error {f['file']}:{f['line']}: {err}", file=sys.stderr)
                    results.append({**public(f), "hash": digest, "score": None, "verdict": "error", "error": err})
                    continue
                row = {**public(f), "hash": digest, "score": score, "verdict": verdict_for(score)}
                results.append(row)
                new_rows.append({"kind": "score", **row})

    dup_results = []
    cluster_jobs = []
    for ci, cluster in enumerate(clusters):
        a, b = cluster["members"][0], cluster["members"][1]
        fa, fb = active[a], active[b]
        digest = hashlib.sha256((fa["snippet"] + "\0" + fb["snippet"]).encode()).hexdigest()
        hit = cache.get(("dup", digest))
        entry = {"cluster": ci, "similarity": round(cluster["similarity"], 3),
                 "a": f"{fa['file']}:{fa['line']} {fa['name']}", "b": f"{fb['file']}:{fb['line']} {fb['name']}"}
        if hit:
            dup_results.append({**entry, "choice": hit.get("choice"), "confidence": hit.get("confidence"), "cached": True})
        else:
            cluster_jobs.append((digest, fa, fb, entry))
    if cluster_jobs:
        print(f"judging {len(cluster_jobs)} duplicate clusters via jev...", file=sys.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
            futures = {pool.submit(jev_choice_dups, fa, fb): (d, e) for d, fa, fb, e in cluster_jobs}
            for future in concurrent.futures.as_completed(futures):
                digest, entry = futures[future]
                choice, confidence, err = future.result()
                if err:
                    errors += 1
                    print(f"dup error cluster {entry['cluster']}: {err}", file=sys.stderr)
                    dup_results.append({**entry, "choice": "error", "error": err})
                    continue
                row = {**entry, "choice": choice, "confidence": confidence}
                dup_results.append(row)
                new_rows.append({"kind": "dup", "hash": digest, **row})

    merge_results = []
    merge_jobs = []
    for mi, cluster in enumerate(merge_clusters):
        a, b = cluster["members"][0], cluster["members"][1]
        fa, fb = active[a], active[b]
        digest = hashlib.sha256((fa["snippet"] + "\0" + fb["snippet"] + "\0merge").encode()).hexdigest()
        hit = cache.get(("merge", digest))
        entry = {"cluster": mi, "similarity": round(cluster["similarity"], 3),
                 "shared_callees": cluster["shared_callees"],
                 "a": f"{fa['file']}:{fa['line']} {fa['name']}", "b": f"{fb['file']}:{fb['line']} {fb['name']}"}
        if hit:
            merge_results.append({**entry, "choice": hit.get("choice"), "confidence": hit.get("confidence"), "cached": True})
        else:
            merge_jobs.append((digest, fa, fb, entry))
    if merge_jobs:
        print(f"judging {len(merge_jobs)} mergeable clusters via jev...", file=sys.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
            futures = {pool.submit(jev_choice_dups, fa, fb, QUESTION_MERGE, MERGE_OPTIONS): (d, e) for d, fa, fb, e in merge_jobs}
            for future in concurrent.futures.as_completed(futures):
                digest, entry = futures[future]
                choice, confidence, err = future.result()
                if err:
                    errors += 1
                    print(f"merge error cluster {entry['cluster']}: {err}", file=sys.stderr)
                    merge_results.append({**entry, "choice": "error", "error": err})
                    continue
                row = {**entry, "choice": choice, "confidence": confidence}
                merge_results.append(row)
                new_rows.append({"kind": "merge", "hash": digest, **row})
    if new_rows:
        args.cache.parent.mkdir(parents=True, exist_ok=True)
        with args.cache.open("a", encoding="utf-8") as fh:
            for row in new_rows:
                fh.write(json.dumps(row, sort_keys=True) + "\n")

    results.sort(key=lambda r: -(r["score"] or 0))
    dup_results.sort(key=lambda r: r["cluster"])
    merge_results.sort(key=lambda r: r["cluster"])
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as fh:
            for row in results:
                fh.write(json.dumps(row, sort_keys=True) + "\n")
            for row in dup_results:
                fh.write(json.dumps({"kind": "dup", **row}, sort_keys=True) + "\n")
            for row in merge_results:
                fh.write(json.dumps({"kind": "merge", **row}, sort_keys=True) + "\n")

    counts = {}
    for row in results:
        counts[row["verdict"]] = counts.get(row["verdict"], 0) + 1
    print(f"classified: {len(results)} flagged tests ({errors} errors)")
    for verdict in ("unnecessary", "excessive", "verbose", "focused", "error"):
        if counts.get(verdict):
            print(f"  {verdict}: {counts[verdict]}")
    for row in results:
        if row["verdict"] in ("unnecessary", "excessive"):
            print(f"{row['verdict'].upper()} {row['score']:.2f} {row['file']}:{row['line']} fn={row['name']} "
                  f"lines={row['lines']} asserts={row['asserts']} [{','.join(row['reasons'])}]")
    dup_counts = {}
    for row in dup_results:
        dup_counts[row["choice"]] = dup_counts.get(row["choice"], 0) + 1
    print(f"duplicate clusters judged: {len(dup_results)} {dict(dup_counts)}")
    for row in dup_results:
        if row["choice"] == "redundant":
            print(f"REDUNDANT conf={row.get('confidence')} sim={row['similarity']} {row['a']} <-> {row['b']}")
    merge_counts = {}
    for row in merge_results:
        merge_counts[row["choice"]] = merge_counts.get(row["choice"], 0) + 1
    print(f"mergeable clusters judged: {len(merge_results)} {dict(merge_counts)}")
    for row in merge_results:
        if row["choice"] == "mergeable":
            print(f"MERGEABLE conf={row.get('confidence')} sim={row['similarity']} "
                  f"shared={','.join(row['shared_callees'])} {row['a']} <-> {row['b']}")
    return 1 if errors else 0


def public(f):
    return {"file": f["file"], "line": f["line"], "name": f["name"], "lines": f["lines"],
            "asserts": f["asserts"], "exact_string_asserts": f["exact_string_asserts"],
            "reasons": f["reasons"], "dup_cluster": f.get("dup_cluster"),
            "merge_cluster": f.get("merge_cluster")}


if __name__ == "__main__":
    sys.exit(main())
