#!/usr/bin/env python3
"""Propose structural Java-ism rewrites (module/type/directory level).

Second pass of the FLEX-263 audit, reported separately from the
surface-idiom pass in scripts/classify_javaisms.py. Where that pass asks
per function, this pass builds MODULE/TYPE/DIRECTORY units from
deterministic histograms -- traits with many impls, directories of tiny
one-type files, Util/Helper/Manager modules, single-impl traits,
exception-type clusters, high-fan-out directory trees, *Item file
families, and parallel type hierarchies sharing stems -- feeds jev the
signatures plus a few representative bodies per unit (never whole
directories), and asks for one proposal category per unit.

PROPOSAL ONLY. The ffdec-lib port map (docs/workflow/ffdec-lib-port.md)
maps Java files to Rust modules 1:1 and AGENTS.md mandates that
structure; adoption of any proposal here needs a user decision to amend
that rule. This script changes no code, AGENTS.md, or the port map.
Each proposal in the summary states what would be lost (port-map /
Java-citation traceability, public API surface, census bookkeeping).

Jev verdicts are review leads, not proof. Payoff/risk/cost columns in
the summary are deterministic heuristics over unit size (files/lines
involved, impl counts, ffdec-lib port-map exposure), documented in
`risk_label`/`cost_label`; they rank proposals, they do not decide them.

Usage:
  scripts/classify_java_structure.py --dry-run
  scripts/classify_javaisms.py --workers 6 ...   (surface pass, separate)
  scripts/classify_java_structure.py --workers 6 --out ~/tmp/javaisms/structural.jsonl --summary ~/tmp/javaisms/structural.md
(run with system python3; `jev` must be on PATH and `jev auth status` ok)
"""

import argparse
import collections
import concurrent.futures
import hashlib
import json
import pathlib
import re
import sys
import threading

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from classify_byte_parity import ROOT, load_cache  # noqa: E402
from classify_javaisms import sample_evenly  # noqa: E402
from test_quality import brace_span, jev_call  # noqa: E402

DEFAULT_CACHE = ROOT / "target" / "jev-java-structure-cache.jsonl"
QUESTION_VERSION = "java-structure-v1"
CACHE_KIND = "structural-choice"
MAX_STATE = 3500

TRAIT_MANY_MIN_IMPLS = 20
TINY_FILE_MAX_LINES = 60
TINY_DIR_MIN_FILES = 10
ITEM_DIR_MIN_FILES = 10
FANOUT_MIN_SUBDIRS = 8
EXCEPTION_DIR_MIN = 4
PARALLEL_MIN_STEMS = 3

TRAIT_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?trait\s+(\w+)")
IMPL_RE = re.compile(r"^\s*impl(?:\s*<[^>]*>)?\s+(?:<[^>]*>\s+)?([\w:]+)\s+for\s+([\w:]+)")
TYPE_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:struct|enum)\s+(\w+)")
FN_SIG_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")

QUESTION = (
    "This unit is a module/type/directory STRUCTURE in a Rust codebase "
    "ported from Java. Does it carry a structural Java-ism with a clearly "
    "better Rust structure, judged by payoff (files/lines/types removed, "
    "duplication deleted, clarity) against what is lost? Choose the single "
    "dominant proposal only when the payoff clearly outweighs the losses; "
    "otherwise choose keep_structure. enum_dispatch: a trait plus many "
    "Box<dyn Trait> impls (one type per file) that an enum with data-table "
    "or match dispatch would replace. group_files: many tiny "
    "one-type-per-file modules that grouping by concept into fewer modules "
    "would simplify. util_to_methods: a Util/Helper/Manager module whose "
    "free functions belong as methods on their main type or in a "
    "Rust-named module. regroup_tree: a module tree mirroring Java "
    "packages where a Rust-natural regrouping (crate split, boundaries, "
    "concept naming) clearly fits. inline_single_impl: a single-impl "
    "trait, abstract-base-plus-one-subclass, wrapper/delegate, or "
    "visitor/listener type replaceable by a concrete type, closure or "
    "enum. error_enum: a hierarchy of Java exception/error structs that "
    "one thiserror enum per module would replace. merge_parallel: "
    "parallel hierarchies (Item + SourceItem + printer/writer types over "
    "the same stems) duplicating data across types, mergeable into fewer "
    "types. keep_structure: the structure is deliberate (including a "
    "1:1 Java-file port mapping), payoff is speculative, or traceability / "
    "API losses outweigh gains. Do not propose moves that only relocate "
    "code without removing files, types or duplication."
)

OPTIONS = {
    "enum_dispatch": "Trait + many one-per-file impls -> enum with table/match dispatch",
    "group_files": "Many tiny one-type files -> grouped by concept into fewer modules",
    "util_to_methods": "Util/Helper/Manager free functions -> methods on main type or Rust-named module",
    "regroup_tree": "Java-package module tree -> Rust-natural regrouping",
    "inline_single_impl": "Single-impl trait/wrapper/visitor -> concrete type, closure or enum",
    "error_enum": "Java exception hierarchy -> thiserror enum per module",
    "merge_parallel": "Parallel Item/Source/printer hierarchies -> merged types",
    "keep_structure": "Deliberate structure, speculative payoff, or losses outweigh gains",
}

WHAT_LOST = {
    "enum_dispatch": "Per-type Java file citations in the port map, open-ended trait extensibility, and per-type census rows; one enum site must be edited per variant.",
    "group_files": "1:1 Java-file mapping for the grouped files and their per-file census rows; diffs span larger modules.",
    "util_to_methods": "The Java utility-class citation trail and any external callers of the module path.",
    "regroup_tree": "The Java package paths everyone navigates by, the port map, and every module path in imports/docs.",
    "inline_single_impl": "The abstraction point (future second impl) and the Java interface citation.",
    "error_enum": "Per-exception-class citations and fine-grained error type identity at match sites.",
    "merge_parallel": "The separate Item/Source/printer type identities and their individual citations; merged types couple the roles.",
    "keep_structure": None,
}


def trait_impl_name(line):
    m = IMPL_RE.match(line)
    if not m:
        return None
    return m.group(1).split("::")[-1], m.group(2).split("::")[-1]


def type_def_name(line):
    m = TYPE_RE.match(line)
    return m.group(1) if m else None


def is_util_name(stem):
    low = stem.lower()
    if low in {"util", "utils", "helper", "helpers", "manager", "managers"}:
        return True
    return bool(re.search(r"(Util|Utils|Helper|Helpers|Manager|Managers)$", stem))


def crate_of(rel):
    parts = pathlib.PurePosixPath(rel).parts
    if parts and parts[0] == "crates" and len(parts) > 1:
        return parts[1]
    if parts and parts[0] == "bin" and len(parts) > 1:
        return "bin/" + parts[1]
    return parts[0] if parts else "?"


def is_generated(rel_path):
    p = pathlib.Path(rel_path)
    return "generated" in p.parts or p.name.endswith(".generated.rs")


def block_from(lines, start):
    """Text of the brace block starting at line index `start` (1-line if none)."""
    end = brace_span(lines, start)
    return "".join(lines[start:end + 1])


def scan_files():
    files = sorted(
        list((ROOT / "crates").glob("*/src/**/*.rs"))
        + list((ROOT / "bin").glob("*/src/**/*.rs"))
    )
    out = []
    for path in files:
        rel = str(path.relative_to(ROOT))
        if is_generated(rel):
            continue
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines(keepends=True)
        out.append({"path": path, "rel": rel, "crate": crate_of(rel),
                    "dir": str(path.parent.relative_to(ROOT)), "lines": lines})
    return out


def collect_units(records):
    trait_defs = {}       # name -> {defining crate -> (rel, line_idx, is_pub)}
    impl_sites = collections.defaultdict(list)  # trait -> [(rel, line_idx, type_name)]
    type_names = collections.defaultdict(set)   # crate -> names
    for rec in records:
        for i, line in enumerate(rec["lines"]):
            m = TRAIT_RE.match(line)
            if m:
                trait_defs.setdefault(m.group(1), {}).setdefault(
                    rec["crate"], (rec["rel"], i, "pub" in line))
            got = trait_impl_name(line)
            if got:
                impl_sites[got[0]].append((rec["rel"], i, got[1]))
            t = type_def_name(line)
            if t:
                type_names[rec["crate"]].add(t)
    by_rel = {r["rel"]: r for r in records}
    units = []

    def add(kind, name, crates, files, nlines, state, metrics):
        units.append({
            "kind": kind, "name": name, "crates": sorted(set(crates)),
            "files": sorted(set(files)), "lines_involved": nlines,
            "state": state[:MAX_STATE], "metrics": metrics,
        })

    # Group impl sites per defining crate (same-named traits in different
    # crates, e.g. genco-as2/as3 ItemFormat, are distinct units).
    trait_groups = []
    for trait, sites in sorted(impl_sites.items()):
        defs = trait_defs.get(trait)
        if not defs:
            continue
        grouped = collections.defaultdict(list)
        for s in sites:
            ic = by_rel[s[0]]["crate"]
            grouped[ic if ic in defs else sorted(defs)[0]].append(s)
        for dc, gsites in sorted(grouped.items()):
            trait_groups.append((trait, dc, gsites, defs[dc]))

    # (m) traits with many impls (in-tree traits only: std traits excluded)
    for trait, def_crate, sites, (rel, idx, is_pub) in trait_groups:
        if len(sites) < TRAIT_MANY_MIN_IMPLS:
            continue
        trait = f"{trait} ({def_crate})"
        lines = by_rel[rel]["lines"]
        sample_impls = []
        for s_rel, s_idx, s_type in sites[:2]:
            sample_impls.append(f"// {s_type} in {s_rel}:\n"
                                + block_from(by_rel[s_rel]["lines"], s_idx)[:900])
        impl_list = ", ".join(f"{t} ({r})" for r, _, t in sites[:40])
        state = (f"TRAIT {trait} ({rel}) impls={len(sites)} pub={is_pub}\n"
                 + block_from(lines, idx)[:900]
                 + f"\nIMPL TYPES ({len(sites)}): {impl_list}\n"
                 + "\n".join(sample_impls))
        files = [r for r, _, _ in sites] + [rel]
        add("trait_many_impls", trait,
            [by_rel[r]["crate"] for r in files], files,
            sum(len(by_rel[r]["lines"]) for r in set(files)), state,
            {"impls": len(sites), "trait_pub": int(is_pub), "trait_file": rel})

    # (q) single-impl traits
    for trait, def_crate, sites, (rel, idx, is_pub) in trait_groups:
        if len(sites) != 1 or len(sites[0][2]) == 1:
            continue  # not exactly one concrete impl (blanket generic impls excluded)
        trait = f"{trait} ({def_crate})"
        lines = by_rel[rel]["lines"]
        s_rel, s_idx, s_type = sites[0]
        state = (f"TRAIT {trait} ({rel}) sole impl {s_type} ({s_rel})\n"
                 + block_from(lines, idx)[:1100]
                 + "\nIMPL:\n" + block_from(by_rel[s_rel]["lines"], s_idx)[:1100])
        add("single_impl_trait", trait,
            [by_rel[rel]["crate"], by_rel[s_rel]["crate"]], [rel, s_rel],
            len(lines) + len(by_rel[s_rel]["lines"]), state,
            {"impls": 1, "trait_pub": int(is_pub), "impl_type": s_type})

    # (n) directories of tiny one-type files; (m/s) *Item file families
    by_dir = collections.defaultdict(list)
    for rec in records:
        by_dir[rec["dir"]].append(rec)
    for directory, recs in sorted(by_dir.items()):
        tiny = [r for r in recs
                if len(r["lines"]) < TINY_FILE_MAX_LINES
                and sum(1 for l in r["lines"] if type_def_name(l)) == 1]
        if len(tiny) >= TINY_DIR_MIN_FILES:
            listing = ", ".join(
                f"{pathlib.Path(r['rel']).name}({len(r['lines'])} lines, "
                f"{next((type_def_name(l) for l in r['lines'] if type_def_name(l)), '?')})"
                for r in tiny[:30])
            samples = "\n".join(
                f"// {r['rel']}:\n" + "".join(r["lines"])[:700] for r in tiny[:3])
            add("tiny_file_dir", directory, [r["crate"] for r in tiny],
                [r["rel"] for r in tiny],
                sum(len(r["lines"]) for r in tiny),
                f"DIRECTORY {directory} tiny files={len(tiny)}\n{listing}\n{samples}",
                {"tiny_files": len(tiny)})
        items = [r for r in recs if pathlib.Path(r["rel"]).stem.endswith("Item")]
        if len(items) >= ITEM_DIR_MIN_FILES:
            listing = ", ".join(pathlib.Path(r["rel"]).name for r in items[:30])
            samples = "\n".join(
                f"// {r['rel']}:\n" + "".join(r["lines"])[:600] for r in items[:3])
            add("item_file_dir", directory, [r["crate"] for r in items],
                [r["rel"] for r in items],
                sum(len(r["lines"]) for r in items),
                f"DIRECTORY {directory} *Item files={len(items)}\n{listing}\n{samples}",
                {"item_files": len(items)})

    # (o) Util/Helper/Manager modules
    for rec in records:
        stem = pathlib.Path(rec["rel"]).stem
        if not is_util_name(stem):
            continue
        fn_sigs = [l.strip() for l in rec["lines"] if FN_SIG_RE.match(l)]
        state = (f"MODULE {rec['rel']} lines={len(rec['lines'])}\n"
                 + "".join(rec["lines"][:25])[:1200]
                 + "\nFUNCTIONS: " + "; ".join(fn_sigs[:25])[:1200])
        add("util_module", rec["rel"], [rec["crate"]], [rec["rel"]],
            len(rec["lines"]), state, {"functions": len(fn_sigs)})

    # (r) exception/error type clusters per directory
    exc_by_dir = collections.defaultdict(list)
    for rec in records:
        for line in rec["lines"]:
            t = type_def_name(line)
            if t and (t.endswith("Exception") or t.endswith("Error")):
                exc_by_dir[rec["dir"]].append((t, rec["rel"]))
    for directory, types in sorted(exc_by_dir.items()):
        exc = [t for t, _ in types if t.endswith("Exception")]
        if len(types) < EXCEPTION_DIR_MIN and len(exc) < 3:
            continue
        files = sorted({r for _, r in types})
        samples = []
        for rec_rel in files[:3]:
            rec = by_rel[rec_rel]
            for i, line in enumerate(rec["lines"]):
                t = type_def_name(line)
                if t and (t.endswith("Exception") or t.endswith("Error")):
                    samples.append(f"// {t} in {rec_rel}:\n"
                                   + block_from(rec["lines"], i)[:350])
                    break
        add("exception_cluster", directory,
            [by_rel[r]["crate"] for r in files], files,
            sum(len(by_rel[r]["lines"]) for r in files),
            f"DIRECTORY {directory} exception/error types={len(types)} "
            f"(Exception-suffixed: {len(exc)})\n"
            + ", ".join(t for t, _ in types[:30]) + "\n" + "\n".join(samples),
            {"types": len(types), "exceptions": len(exc)})

    # (p) high fan-out directories (Java-package-like trees)
    subdirs = collections.defaultdict(set)
    for rec in records:
        parts = pathlib.PurePosixPath(rec["dir"]).parts
        for i in range(2, len(parts)):
            subdirs["/".join(parts[:i])].add("/".join(parts[:i + 1]))
    for directory, subs in sorted(subdirs.items()):
        if len(subs) < FANOUT_MIN_SUBDIRS:
            continue
        under = [r for r in records if r["rel"].startswith(directory + "/")]
        if len(under) < 20:
            continue
        listing = []
        for sub in sorted(subs):
            n = sum(1 for r in under if r["rel"].startswith(sub + "/"))
            listing.append(f"{pathlib.Path(sub).name}({n} files)")
        samples = ", ".join(r["rel"] for r in under[:15])
        add("fanout_dir", directory, [r["crate"] for r in under],
            [r["rel"] for r in under[:40]],
            sum(len(r["lines"]) for r in under),
            f"DIRECTORY {directory} subdirs={len(subs)} files={len(under)}\n"
            + ", ".join(listing) + f"\nSAMPLE FILES: {samples}",
            {"subdirs": len(subs), "files": len(under)})

    # (s) parallel hierarchies: shared stems across Item/Source/printer types
    for crate, names in sorted(type_names.items()):
        stems = collections.defaultdict(list)
        for n in names:
            for suf in ("SourceItem", "TextWriter", "Printer", "Item"):
                if n.endswith(suf) and len(n) > len(suf):
                    stems[n[:-len(suf)]].append(n)
                    break
        shared = {s: v for s, v in stems.items() if len(v) >= 3}
        if len(shared) < PARALLEL_MIN_STEMS:
            continue
        listing = "; ".join(f"{s}: {', '.join(sorted(v))}"
                            for s, v in sorted(shared.items())[:20])
        add("parallel_hierarchy", crate, [crate], [],
            0, f"CRATE {crate} parallel stems={len(shared)}\n{listing}",
            {"stems": len(shared),
             "examples": {s: sorted(v) for s, v in sorted(shared.items())[:20]}})

    units.sort(key=lambda u: (u["kind"], u["name"]))
    for u in units:
        u["hash"] = hashlib.sha256(u["state"].encode()).hexdigest()
    return units


def risk_label(unit):
    if unit["kind"] == "parallel_hierarchy":
        return "high (cross-hierarchy API merge)"
    if "ffdec-lib" in unit["crates"]:
        base = "high (1:1 port-map traceability + census)"
    elif unit["metrics"].get("trait_pub"):
        return "medium (pub API)"
    else:
        return "medium"
    if unit["metrics"].get("trait_pub"):
        return base + "; pub trait API"
    return base


def cost_label(unit):
    files = len(unit["files"]) or unit["metrics"].get("stems", 0)
    if files >= 50:
        return "L"
    if files >= 10:
        return "M"
    return "S"


def payoff_key(row):
    conf = row["confidence"] or 0
    proposed = row["category"] not in (None, "keep_structure") and not row["error"]
    return (0 if proposed else 1, -conf, -row["lines_involved"], -len(row["files"]))


def jev_ask(unit):
    state = f"STRUCTURE UNIT {unit['kind']} {unit['name']}:\n{unit['state']}"
    cmd = ["jev", "choice", "-q", QUESTION, "-s", state]
    for key, desc in OPTIONS.items():
        cmd += ["-o", f"{key}={desc}"]
    out, err = jev_call(cmd)
    if err:
        return None, None, err
    try:
        answer = json.loads(out)["answers"]["answer"]
        return answer["choice"], answer.get("confidence"), None
    except (ValueError, KeyError, TypeError) as exc:
        return None, None, f"unparsable jev output: {exc}"


_CACHE_LOCK = threading.Lock()


def classify(unit, cache, cache_path):
    key = (CACHE_KIND, unit["hash"], QUESTION_VERSION)
    hit = cache.get(key)
    cached = hit is not None
    if cached:
        category, confidence, error = hit.get("verdict"), hit.get("confidence"), hit.get("error")
    else:
        category, confidence, error = jev_ask(unit)
        if not error:
            with _CACHE_LOCK:
                with cache_path.open("a", encoding="utf-8") as handle:
                    handle.write(json.dumps({
                        "kind": CACHE_KIND, "hash": unit["hash"], "qver": QUESTION_VERSION,
                        "verdict": category, "confidence": confidence,
                    }, sort_keys=True) + "\n")
    return {
        "kind": unit["kind"], "name": unit["name"], "crates": unit["crates"],
        "files": unit["files"], "file_count": len(unit["files"]),
        "lines_involved": unit["lines_involved"], "metrics": unit["metrics"],
        "hash": unit["hash"], "category": category, "confidence": confidence,
        "cached": cached, "error": error,
    }


def write_summary(results, path):
    ranked = sorted(results, key=payoff_key)
    per_kind = collections.Counter(r["kind"] for r in results)
    per_cat = collections.Counter(
        r["category"] or "error" for r in results)
    lines = [
        "# Structural Java-isms — proposals (jev leads, NOT adopted)",
        "",
        "Proposal only: adoption needs a user decision amending the 1:1 "
        "file-by-file port mandate (AGENTS.md + docs/workflow/ffdec-lib-port.md). "
        "Nothing here is implemented by this audit.",
        "",
        f"- Question version: `{QUESTION_VERSION}`; units judged: {len(results)}",
        f"- Units by kind: {dict(sorted(per_kind.items()))}",
        f"- Verdicts: {dict(sorted(per_cat.items()))}",
        "",
        "## Ranked proposals",
        "",
        "| # | category | conf | unit | crates | files | lines | payoff | risk | cost | what is lost |",
        "|---:|---|---:|---|---|---:|---:|---|---|---|",
    ]
    for i, r in enumerate(ranked, 1):
        shown_files = (r["metrics"].get("files", r["file_count"])
                       if r["kind"] == "fanout_dir" else r["file_count"])
        payoff = f"{shown_files} files / {r['lines_involved']} lines"
        if r["metrics"]:
            payoff += "; " + ", ".join(f"{k}={v}" for k, v in r["metrics"].items()
                                        if not isinstance(v, dict))
        lost = WHAT_LOST.get(r["category"] or "") or "-"
        lines.append(
            f"| {i} | {r['category']} | {r['confidence']} | {r['kind']} `{r['name']}` "
            f"| {', '.join(r['crates'])} | {shown_files} | {r['lines_involved']} "
            f"| {payoff} | {risk_label(r)} | {cost_label(r)} | {lost} |"
        )
    lines += ["", "## Method notes", "",
              "- Payoff = files/lines involved (plus kind metrics); risk = pub-API "
              "and ffdec-lib port-map/census exposure; cost = S/M/L by files involved.",
              "- Jev saw signatures/signatures lists plus a few representative "
              "bodies per unit (state capped), never whole directories.",
              "- Overlapping units (e.g. a trait unit and its directory units) "
              "are the same underlying hierarchy seen at two granularities; "
              "dedupe by path before acting."]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dry-run", action="store_true", help="unit histogram only, no jev calls")
    parser.add_argument("--workers", type=int, default=6)
    parser.add_argument("--limit", type=int, default=None)
    parser.add_argument("--sample", type=int, default=None)
    parser.add_argument("--cache", type=pathlib.Path, default=DEFAULT_CACHE)
    parser.add_argument("--out", type=pathlib.Path, help="write JSONL results here")
    parser.add_argument("--summary", type=pathlib.Path, help="write ranked structural.md here")
    args = parser.parse_args(argv)
    if args.limit is not None and args.sample is not None:
        parser.error("give at most one of --limit/--sample")

    records = scan_files()
    units = collect_units(records)
    prefilter = len(units)
    if args.limit is not None:
        units = units[:args.limit]
    elif args.sample is not None:
        units = sample_evenly(units, args.sample)

    if args.dry_run:
        print(json.dumps({
            "question_version": QUESTION_VERSION,
            "files_scanned": len(records),
            "units": len(units),
            "prefilter_units": prefilter,
            "per_kind": dict(sorted(collections.Counter(u["kind"] for u in units).items())),
            "units_list": [{"kind": u["kind"], "name": u["name"],
                            "files": len(u["files"]), "lines": u["lines_involved"],
                            "metrics": {k: v for k, v in u["metrics"].items()
                                        if not isinstance(v, dict)}}
                           for u in units],
        }, sort_keys=True))
        return 0

    cache_path = args.cache
    cache_path.parent.mkdir(parents=True, exist_ok=True)
    cache = load_cache(cache_path)
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as pool:
        results = list(pool.map(lambda u: classify(u, cache, cache_path), units))

    counts = collections.Counter(r["error"] or r["category"] or "unknown" for r in results)
    errors = sum(1 for r in results if r["error"])
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        with args.out.open("w", encoding="utf-8") as handle:
            for r in results:
                handle.write(json.dumps(r, sort_keys=True) + "\n")
    if args.summary:
        write_summary(results, args.summary)
    print(json.dumps({
        "total": len(results), "verdicts": dict(sorted(counts.items())),
        "errors": errors, "prefilter_units": prefilter,
    }, sort_keys=True))
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
