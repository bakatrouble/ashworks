"""Method-level reachability closure and branch/cost-ranked gap reports."""
from __future__ import annotations

import csv
import json
import pathlib
import re
import shutil

from . import common


def velocity_methods(repo_root: pathlib.Path = common.ROOT) -> set[str]:
    """Public model method names called reflectively from *.vm templates."""
    methods: set[str] = set()
    props: set[str] = set()
    src = repo_root / "apache-flex-sdk-4.16.1-src/modules/compiler/src/java"
    pat_expr = re.compile(r"\$\{?[A-Za-z_]\w*\}?(?:\s*\.\s*[A-Za-z_]\w*(?:\([^)]*\))?)+")
    pat_part = re.compile(r"\.\s*([A-Za-z_]\w*)\s*(\([^)]*\))?")
    for vm in sorted(src.rglob("*.vm")):
        text = vm.read_text(errors="ignore")
        for expr in pat_expr.finditer(text):
            for part in pat_part.finditer(expr.group(0)):
                name, call = part.group(1), part.group(2)
                if call is not None:
                    methods.add(name)
                else:
                    props.add(name)
    def cap(s: str) -> str:
        return s[:1].upper() + s[1:]
    for prop in props:
        methods.add("get" + cap(prop))
        methods.add("is" + cap(prop))
    return methods


def run_reach(work_dir: pathlib.Path, repo_root: pathlib.Path = common.ROOT) -> pathlib.Path:
    """Compile and run the bundled classfile reachability analyzer."""
    work_dir.mkdir(parents=True, exist_ok=True)
    classes = work_dir / "reach-classes"
    classes.mkdir(exist_ok=True)
    java_src = pathlib.Path(__file__).with_name("Reach.java")
    class_file = classes / "Reach.class"
    if not class_file.exists() or class_file.stat().st_mtime < java_src.stat().st_mtime:
        rc, _out, err = common.run_cmd(
            [common.JAVAC_TOOL, "-d", str(classes), str(java_src)], timeout=120
        )
        if rc != 0:
            raise RuntimeError(f"javac Reach.java failed: {err}")
    vfile = work_dir / "velocity-methods.txt"
    vfile.write_text("\n".join(sorted(velocity_methods(repo_root))) + "\n")
    out = work_dir / "reach.tsv"
    jars = [str(p) for p in common.jar_paths()]
    cmd = [common.JAVA_TOOL, "-cp", str(classes), "Reach", str(out),
           str(len(common.PROJECT_JARS)), str(vfile), *jars]
    rc, _stdout, err = common.run_cmd(cmd, timeout=300)
    if rc != 0:
        raise RuntimeError(f"reachability analyzer failed: {err}")
    return out


def load_exclusions(path: pathlib.Path | None) -> list[dict]:
    if path is None or not path.is_file():
        return []
    rows = []
    for line_no, line in enumerate(path.read_text().splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ValueError(f"{path}:{line_no}: invalid JSON: {exc}") from exc
        rows.append(row)
    return rows


def _excluded_lines(exclusions: list[dict]) -> dict[tuple[str, str, str], set[int]]:
    out: dict[tuple[str, str, str], set[int]] = {}
    for row in exclusions:
        key = (row.get("owner", ""), row.get("name", ""), row.get("desc", ""))
        out.setdefault(key, set()).update(int(n) for n in row.get("lines", []))
    return out


def build_gaps(reach_tsv: pathlib.Path, xml_path: pathlib.Path, out_dir: pathlib.Path,
               exclusions_path: pathlib.Path | None = None,
               previous_summary: pathlib.Path | None = None) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    scope = common.load_scope()
    class_to_source, source_lines = common.load_jacoco_xml(xml_path)
    methods = common.load_reach(reach_tsv)
    exclusions = load_exclusions(exclusions_path)
    excl_by_method = _excluded_lines(exclusions)

    # Reachable lines per source file, from all reachable methods sharing it.
    reach_by_src: dict[tuple[str, str], set[int]] = {}
    for m in methods:
        if not m["reachable"] or not m["lines"]:
            continue
        key = class_to_source.get(m["owner"])
        if not key:
            continue
        pkg, sf = key
        if not common.in_scope(pkg.replace("/", "."), sf, scope):
            continue
        excluded = excl_by_method.get((m["owner"], m["name"], m["desc"]), set())
        reach_by_src.setdefault(key, set()).update(n for n in m["lines"] if n not in excluded)

    total_reach = covered_reach = missed_reach = 0
    total_all = covered_all = 0
    branch_missed_reach = branch_covered_reach = 0
    for key, lines in source_lines.items():
        pkg, sf = key
        if not common.in_scope(pkg.replace("/", "."), sf, scope):
            continue
        rlines = reach_by_src.get(key, set())
        for nr, info in lines.items():
            total_all += 1
            covered_all += info["covered"]
            if nr in rlines:
                total_reach += 1
                covered_reach += info["covered"]
                missed_reach += 1 - info["covered"]
                branch_missed_reach += info["mb"]
                branch_covered_reach += info["cb"]

    # Per-method ranking with branch gaps and trigger effort.
    method_rows = []
    file_stats: dict[tuple[str, str], dict[str, int]] = {}
    for m in methods:
        if not m["reachable"] or not m["lines"]:
            continue
        key = class_to_source.get(m["owner"])
        if not key:
            continue
        pkg, sf = key
        pd = pkg.replace("/", ".")
        if not common.in_scope(pd, sf, scope):
            continue
        cov_lines = source_lines.get(key, {})
        excluded = excl_by_method.get((m["owner"], m["name"], m["desc"]), set())
        kept = [n for n in m["lines"] if n in cov_lines and n not in excluded]
        missed = [n for n in kept if not cov_lines[n]["covered"]]
        missed_br = [n for n in kept if cov_lines[n]["mb"] > 0]
        br_missed = sum(cov_lines[n]["mb"] for n in kept)
        covered_count = len(kept) - len(missed)
        label, cost = common.trigger_class(m["owner"], m["depth"])
        stats = file_stats.setdefault((pd, sf), {
            "missed_lines": 0, "reachable_lines": 0, "covered_lines": 0,
            "missed_branches": 0, "depth_min": m["depth"] if m["depth"] >= 0 else 999,
        })
        stats["missed_lines"] += len(missed)
        stats["reachable_lines"] += len(kept)
        stats["covered_lines"] += covered_count
        stats["missed_branches"] += br_missed
        if 0 <= m["depth"] < stats["depth_min"]:
            stats["depth_min"] = m["depth"]
        if missed or br_missed:
            score = round((len(missed) + 0.25 * br_missed) / cost, 3)
            method_rows.append({
                "missed_lines": len(missed), "missed_branches": br_missed,
                "reachable_lines": len(kept),
                "covered_lines": covered_count, "depth": m["depth"],
                "trigger_class": label, "cost": cost, "score": score,
                "owner": m["owner"], "name": m["name"], "desc": m["desc"],
                "lines": ",".join(map(str, missed)),
                "branch_lines": ",".join(map(str, missed_br)),
            })
    method_rows.sort(key=lambda r: (-r["score"], -r["missed_lines"],
                                    r["owner"], r["name"], r["desc"]))

    def write_tsv(path: pathlib.Path, cols: list[str], rows: list[dict]) -> None:
        with path.open("w", newline="") as fh:
            writer = csv.DictWriter(fh, fieldnames=cols, delimiter="\t",
                                    extrasaction="ignore", lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)

    method_cols = ["missed_lines", "missed_branches", "reachable_lines",
                   "covered_lines", "depth", "trigger_class", "cost", "score",
                   "owner", "name", "desc", "lines", "branch_lines"]
    write_tsv(out_dir / "missed-reachable.tsv", method_cols, method_rows)

    file_rows = []
    for (pd, sf), s in file_stats.items():
        reachable = s["reachable_lines"]
        missed = s["missed_lines"]
        label, cost = common.trigger_class(sf.replace(".java", ""), s["depth_min"])
        file_rows.append({
            "missed_lines": missed, "missed_branches": s["missed_branches"],
            "reachable_lines": reachable, "covered_lines": s["covered_lines"],
            "depth": s["depth_min"] if s["depth_min"] != 999 else -1,
            "trigger_class": label, "cost": cost,
            "score": round((missed + 0.25 * s["missed_branches"]) / max(1, cost), 3),
            "package": pd, "sourcefile": sf,
        })
    file_rows.sort(key=lambda r: (-r["score"], -r["missed_lines"], r["package"], r["sourcefile"]))
    file_cols = ["missed_lines", "missed_branches", "reachable_lines", "covered_lines",
                 "depth", "trigger_class", "cost", "score", "package", "sourcefile"]
    write_tsv(out_dir / "missed-files.tsv", file_cols, file_rows)

    summary = {
        "reachable_lines": total_reach,
        "covered_reachable_lines": covered_reach,
        "missed_reachable_lines": missed_reach,
        "reachable_coverage_pct": round(100.0 * covered_reach / total_reach, 2) if total_reach else 0.0,
        "all_in_scope_lines": total_all,
        "covered_all_lines": covered_all,
        "raw_coverage_pct": round(100.0 * covered_all / total_all, 2) if total_all else 0.0,
        "reachable_branches_missed": branch_missed_reach,
        "reachable_branches_covered": branch_covered_reach,
        "methods_with_gaps": len(method_rows),
        "files_with_gaps": len(file_rows),
        "excluded_method_entries": len(exclusions),
    }
    if previous_summary and previous_summary.is_file():
        prev = json.loads(previous_summary.read_text())
        summary["delta"] = {
            "covered_reachable_lines": covered_reach - prev.get("covered_reachable_lines", 0),
            "missed_reachable_lines": missed_reach - prev.get("missed_reachable_lines", 0),
            "reachable_lines": total_reach - prev.get("reachable_lines", 0),
            "reachable_coverage_pct": round(
                summary["reachable_coverage_pct"] - prev.get("reachable_coverage_pct", 0.0), 2),
        }
    common.write_json(out_dir / "summary.json", summary)
    write_gap_markdown(out_dir / "report.md", summary, method_rows, file_rows)
    return summary


def write_gap_markdown(path: pathlib.Path, summary: dict, methods: list[dict],
                       files: list[dict]) -> None:
    lines = [
        "# Reachable coverage gap report", "",
        f"- Reachable in-scope lines: {summary['reachable_lines']}",
        f"- Covered reachable lines: {summary['covered_reachable_lines']}",
        f"- Missed reachable lines: {summary['missed_reachable_lines']}",
        f"- Reachable coverage: {summary['reachable_coverage_pct']}%",
        f"- Raw in-scope coverage: {summary['raw_coverage_pct']}%",
        f"- Missed reachable branches: {summary['reachable_branches_missed']}", "",
    ]
    if "delta" in summary:
        lines += ["## Delta vs previous summary", "",
                  "```json", json.dumps(summary["delta"], indent=2), "```", ""]
    lines += ["## Top target files", "",
              "| rank | score | missed lines | missed branches | trigger | file |",
              "|---:|---:|---:|---:|---|---|"]
    for i, row in enumerate(files[:20], 1):
        lines.append(f"| {i} | {row['score']} | {row['missed_lines']} | "
                     f"{row['missed_branches']} | {row['trigger_class']} | "
                     f"`{row['package']}.{row['sourcefile']}` |")
    lines += ["", "## Top target methods", "",
              "| rank | score | missed lines | missed branches | cost | trigger | method |",
              "|---:|---:|---:|---:|---:|---|---|"]
    for i, row in enumerate(methods[:30], 1):
        lines.append(f"| {i} | {row['score']} | {row['missed_lines']} | "
                     f"{row['missed_branches']} | {row['cost']} | {row['trigger_class']} | "
                     f"`{row['owner']}.{row['name']}{row['desc']}` |")
    path.write_text("\n".join(lines) + "\n")
