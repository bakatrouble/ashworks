"""Coverage-guided candidate runner with automatic keep/reject and refresh."""
from __future__ import annotations

import json
import os
import pathlib
import shutil

from . import common, reachability


def _collect_execs(paths: list[pathlib.Path]) -> list[pathlib.Path]:
    execs: list[pathlib.Path] = []
    for path in paths:
        if path.is_dir():
            execs.extend(sorted(path.glob("*.exec")))
        elif path.is_file():
            execs.append(path)
        else:
            raise FileNotFoundError(f"baseline exec not found: {path}")
    if not execs:
        raise ValueError("no baseline .exec files found")
    return execs


def _reachable_line_keys(reach_tsv: pathlib.Path, xml_path: pathlib.Path) -> set[tuple[str, str, int]]:
    class_to_source, source_lines = common.load_jacoco_xml(xml_path)
    scope = common.load_scope()
    keys: set[tuple[str, str, int]] = set()
    for m in common.load_reach(reach_tsv):
        if not m["reachable"] or not m["lines"]:
            continue
        key = class_to_source.get(m["owner"])
        if not key:
            continue
        pkg, sf = key
        if not common.in_scope(pkg.replace("/", "."), sf, scope):
            continue
        cov_lines = source_lines.get(key, {})
        for nr in m["lines"]:
            if nr in cov_lines:
                keys.add((pkg, sf, nr))
    return keys


def _covered_state(xml_path: pathlib.Path,
                   reachable: set[tuple[str, str, int]]) -> dict[tuple[str, str, int], tuple[int, int]]:
    _class_to_source, source_lines = common.load_jacoco_xml(xml_path)
    state: dict[tuple[str, str, int], tuple[int, int]] = {}
    for (pkg, sf), lines in source_lines.items():
        for nr, info in lines.items():
            key = (pkg, sf, nr)
            if key in reachable:
                state[key] = (info["covered"], info["cb"])
    return state


def _delta(old: dict[tuple[str, str, int], tuple[int, int]],
           new: dict[tuple[str, str, int], tuple[int, int]]) -> tuple[list, int]:
    new_lines = []
    new_branches = 0
    for key, (covered, cb) in new.items():
        old_covered, old_cb = old.get(key, (0, 0))
        if covered > old_covered:
            new_lines.append(key)
        if cb > old_cb:
            new_branches += cb - old_cb
    new_lines.sort()
    return new_lines, new_branches


def run_guided(candidates_dir: pathlib.Path, out_dir: pathlib.Path,
               baseline_exec: list[pathlib.Path],
               reach_tsv: pathlib.Path | None = None,
               keep_dir: pathlib.Path | None = None,
               port_bin: pathlib.Path | None = None,
               exclusions: pathlib.Path | None = None,
               refresh_out: pathlib.Path | None = None,
               timeout: int = 300) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    work_root = out_dir / "work"
    exec_root = out_dir / "exec"
    if work_root.exists():
        shutil.rmtree(work_root)
    if exec_root.exists():
        shutil.rmtree(exec_root)
    work_root.mkdir(parents=True)
    exec_root.mkdir(parents=True)

    if reach_tsv is None:
        reach_tsv = reachability.run_reach(out_dir / "reach")
    baseline_files = _collect_execs(baseline_exec)
    running_exec = out_dir / "running.exec"
    common.jacoco_merge(baseline_files, running_exec)
    running_xml = out_dir / "running.xml"
    common.jacoco_report(running_exec, running_xml)
    reachable = _reachable_line_keys(reach_tsv, running_xml)
    state = _covered_state(running_xml, reachable)

    candidates = sorted(p for p in candidates_dir.iterdir() if (p / "case.json").is_file())
    rows = []
    accepted = rejected = 0
    if keep_dir:
        keep_dir.mkdir(parents=True, exist_ok=True)
    for cand in candidates:
        meta = json.loads((cand / "case.json").read_text())
        cid = meta.get("id", cand.name)
        work = work_root / cid
        common.copy_case_inputs(cand, work)
        argv = []
        if not meta.get("bare"):
            argv += [f"-link-report={work / 'link-report.xml'}", f"-output={work / 'output.swf'}"]
        argv += list(meta.get("extra_args", []))
        if meta.get("main"):
            argv.append(meta["main"])
        cand_exec = exec_root / f"{cid}.exec"
        rc, so, se = common.run_cmd(
            [str(common.WRAPPER), str(cand_exec), *argv], cwd=work,
            extra_env={"JACOCO_AGENT": str(common.JACOCO / "lib/jacocoagent.jar"),
                       "JAVA_COV": common.JAVA_COV, "LC_ALL": "C"},
            timeout=timeout,
        )
        decision = "reject"
        new_lines: list = []
        new_branches = 0
        row = {"id": cid, "source": cand.name, "exit": rc, "decision": decision,
               "new_lines": 0, "new_branches": 0}
        if cand_exec.is_file():
            tmp_merged = out_dir / "candidate-merged.exec"
            tmp_xml = out_dir / "candidate.xml"
            common.jacoco_merge([running_exec, cand_exec], tmp_merged)
            common.jacoco_report(tmp_merged, tmp_xml)
            cand_state = _covered_state(tmp_xml, reachable)
            new_lines, new_branches = _delta(state, cand_state)
            if new_lines or new_branches:
                decision = "keep"
                accepted += 1
                os.replace(tmp_merged, running_exec)
                os.replace(tmp_xml, running_xml)
                state = cand_state
                if keep_dir:
                    pending = keep_dir / ".pending"
                    if pending.exists():
                        shutil.rmtree(pending)
                    shutil.copytree(cand, pending)
                    if (pending / "case.json").is_file():
                        m2 = json.loads((pending / "case.json").read_text())
                        m2["id"] = cid
                        (pending / "case.json").write_text(json.dumps(m2, indent=2) + "\n")
                    dest = keep_dir / cid
                    if dest.exists():
                        shutil.rmtree(dest)
                    pending.rename(dest)
            else:
                rejected += 1
        else:
            rejected += 1
            row["error"] = "no jacoco exec produced"
        if port_bin:
            try:
                prc, pso, pse = common.run_cmd([str(port_bin), *(["mxmlc"] if port_bin.stem == "ashworks-compat" else []), *argv], cwd=work,
                                               extra_env={"FLEX_HOME": str(common.FLEX_HOME)},
                                               timeout=timeout)
                _raw, so_sha = common.normalize(so, work)
                _raw2, se_sha = common.normalize(se, work)
                _raw3, pso_sha = common.normalize(pso, work)
                _raw4, pse_sha = common.normalize(pse, work)
                gap = (prc != rc or pso_sha != so_sha or pse_sha != se_sha)
                row.update({"port_exit": prc, "port_gap": gap,
                            "port_stderr_sha256": pse_sha})
            except Exception as exc:  # noqa: BLE001 - report port failure only
                row.update({"port_exit": -1, "port_gap": True, "port_error": str(exc)})
        if work.exists():
            shutil.rmtree(work)
        row.update({"decision": decision, "new_lines": len(new_lines),
                    "new_branches": new_branches,
                    "added_lines": [f"{p}:{sf}:{nr}" for p, sf, nr in new_lines]})
        rows.append(row)
        print(f"{decision:6} {cid:40} +{len(new_lines):3} lines +{new_branches:3} branches", flush=True)

    report = out_dir / "guided-report.jsonl"
    report.write_text("".join(json.dumps(r, sort_keys=True) + "\n" for r in rows))
    summary = {
        "candidates": len(candidates),
        "accepted": accepted, "rejected": rejected,
        "kept": [r["id"] for r in rows if r["decision"] == "keep"],
        "reachable_line_items": len(reachable),
        "report": str(report),
    }
    if refresh_out:
        summary["refreshed"] = reachability.build_gaps(
            reach_tsv, running_xml, refresh_out, exclusions, refresh_out / "summary.json"
        )
    common.write_json(out_dir / "guided-summary.json", summary)
    return summary
