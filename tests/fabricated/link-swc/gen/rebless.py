"""Materialize kept link-swc cases and (re-)bless fingerprints (stdlib only).

Regenerates candidates deterministically (seeded; SWC fixtures are frozen
under assets/), runs the kept subset through the reference binary SDK
(mxmlc via bin/mxmlc, compc via the java launcher), and writes cases/<id>/
plus cases.tsv. kept.json records the greedy selection and deltas.
"""
# /// script
# requires-python = ">=3.11"
# ///

from __future__ import annotations

import argparse
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from common import FLEX_HOME  # noqa: E402
from common import canon_catalog, canon_lines, canon_link, swf_abc_sha256, swf_tags  # noqa: E402
from compile_all import swc_info, swc_masked_digests  # noqa: E402
import generate  # noqa: E402


def run_case_mxmlc(src: pathlib.Path, argv: list, main: str,
                   work: pathlib.Path, noreport: bool = False,
                   mask_sizes: bool = False) -> dict:
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(src, work, ignore=shutil.ignore_patterns("fingerprint.json"))
    ws = str(pathlib.Path(__file__).resolve().parents[4])
    flex = FLEX_HOME
    cmd = [f"{flex}/bin/mxmlc"]
    if not noreport:
        cmd.append(f"-link-report={work}/link-report.xml")
    cmd += [f"-output={work}/output.swf", *argv, main]
    env = dict(os.environ, FLEX_HOME=flex,
               PLAYERGLOBAL_HOME=flex + "/frameworks/libs/player")
    env.pop("DISPLAY", None)
    pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                        capture_output=True, text=True, timeout=300, env=env)
    so = canon_lines(pr.stdout, str(work), flex, ws)
    se = canon_lines(pr.stderr, str(work), flex, ws)
    tags, nbytes = swf_tags(work / "output.swf")
    hashes = swf_abc_sha256(work / "output.swf")
    link = work / "link-report.xml"
    if link.exists():
        link_text = canon_link(link.read_text(errors="replace"),
                               str(work), flex, ws, mask_sizes)
        lsha = hashlib.sha256(link_text.encode()).hexdigest()
    else:
        lsha = None
    return {"command": ["mxmlc", *argv, main], "exit": pr.returncode,
            "stdout_norm": so, "stderr_norm": se,
            "stdout_norm_sha256": hashlib.sha256(so.encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(se.encode()).hexdigest(),
            "swf_tags": tags, "swf_abc_sha256": hashes, "swf_bytes": nbytes,
            "swf_volatile": False, "link_report_sha256": lsha}


def run_case_compc(src: pathlib.Path, argv: list, out_name: str,
                   work: pathlib.Path, sort_scripts: bool = False) -> dict:
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(src, work, ignore=shutil.ignore_patterns("fingerprint.json"))
    ws = str(pathlib.Path(__file__).resolve().parents[4])
    flex = FLEX_HOME
    java = os.environ.get("JAVA_COV",
                          "/usr/lib/jvm/java-8-openjdk/jre/bin/java")
    cmd = [java, "-Xmx384m", "-Dsun.io.useCanonCaches=false",
           "-Djava.util.Arrays.useLegacyMergeSort=true",
           "-jar", f"{flex}/lib/compc.jar",
           f"+flexlib={flex}/frameworks", *argv]
    env = dict(os.environ, FLEX_HOME=flex,
               PLAYERGLOBAL_HOME=flex + "/frameworks/libs/player")
    env.pop("DISPLAY", None)
    pr = subprocess.run(cmd, cwd=work, stdin=subprocess.DEVNULL,
                        capture_output=True, text=True, timeout=300, env=env)
    so = canon_lines(pr.stdout, str(work), flex, ws)
    se = canon_lines(pr.stderr, str(work), flex, ws)
    entries, sha, total = swc_info(work / out_name, sort_scripts)
    digests = swc_masked_digests(work / out_name)
    return {"command": ["compc", *argv], "exit": pr.returncode,
            "stdout_norm": so, "stderr_norm": se,
            "stdout_norm_sha256": hashlib.sha256(so.encode()).hexdigest(),
            "stderr_norm_sha256": hashlib.sha256(se.encode()).hexdigest(),
            "swc_entries": entries, "swc_bytes": total,
            "swf_masked_sha256": digests,
            "swc_volatile": False, "catalog_sha256": sha}


def tags_equal(a: list, b: list, names_only: bool = False) -> bool:
    if names_only:
        return [t[0] for t in a] == [t[0] for t in b]
    return a == b


def frame_hash_segments(tags: list, hashes: list) -> list:
    """DoABC hashes grouped by frame segment (split at `ShowFrame`),
    each segment sorted: the FRAME-DOABC-ORDER multiset view the Rust
    runner compares (producer order inside a frame is incidental)."""
    segs, cur, ordinal = [], [], 0
    for t in tags:
        if t[0] == "ShowFrame":
            segs.append(sorted(cur))
            cur = []
        elif t[0] == "DoABC":
            cur.append(hashes[ordinal] if ordinal < len(hashes) else None)
            ordinal += 1
    segs.append(sorted(cur, key=lambda x: (x is None, x or "")))
    return segs


def bless_one(cid: str, k: dict, manifest: dict, tmp: pathlib.Path,
              root: pathlib.Path, check: bool) -> tuple | int:
    """Bless or check one case. Returns the cases.tsv row, or 1/0 in check mode."""
    m = manifest[cid]
    tool, argv = m["tool"], m["argv"]
    # Per-case canon flags declared in the stored fingerprint survive a
    # re-bless (they select the masked/sorted digest variants).
    old_fp = {}
    fp_existing = root / "cases" / cid / "fingerprint.json"
    if fp_existing.exists():
        old_fp = json.loads(fp_existing.read_text())
    mask_sizes = bool(old_fp.get("link_sizes_masked"))
    sort_scripts = bool(old_fp.get("catalog_scripts_sorted"))
    if tool == "compc":
        out_name = m["opts"].get("out", "out.swc")
        runs = [run_case_compc(
            manifest["_root"] / cid, argv, out_name,
            tmp / f"{cid}-r{i}", sort_scripts) for i in range(3)]
        key = lambda r: (r["exit"], r["stdout_norm"],
                         r["stderr_norm"], r["catalog_sha256"])
        # SWC-MASKED-BODY: entries carrying a masked digest are judged
        # by the digest, not the compressed size (deflate/timestamp
        # jitter), so masked entries do not flip `swc_volatile`.
        vol_key = lambda r: [(e["name"],
                              r["swf_masked_sha256"].get(e["name"], e["size"]))
                             for e in r["swc_entries"]]
    else:
        norep = bool(m.get("opts", {}).get("noreport"))
        runs = [run_case_mxmlc(
            manifest["_root"] / cid, argv, m["main"],
            tmp / f"{cid}-r{i}", norep, mask_sizes) for i in range(3)]
        key = lambda r: (r["exit"], r["stdout_norm"],
                         r["stderr_norm"],
                         r["link_report_sha256"])
        vol_key = lambda r: r["swf_tags"]
    groups: dict[tuple, list] = {}
    for r in runs:
        groups.setdefault(key(r), []).append(r)
    best = max(groups.values(), key=len)
    if len(best) < 3:
        if tool == "compc":
            runs += [run_case_compc(
                manifest["_root"] / cid, argv, out_name,
                tmp / f"{cid}-r{i}", sort_scripts) for i in range(3, 5)]
        else:
            norep = bool(m.get("opts", {}).get("noreport"))
            runs += [run_case_mxmlc(
                manifest["_root"] / cid, argv, m["main"],
                tmp / f"{cid}-r{i}", norep, mask_sizes) for i in range(3, 5)]
        groups = {}
        for r in runs:
            groups.setdefault(key(r), []).append(r)
        best = max(groups.values(), key=len)
    got = best[0]
    agree = len(best) == len(runs)
    volatile = not all(tags_equal(vol_key(r), vol_key(got))
                       for r in runs)
    if not agree:
        print(f"UNSTABLE-TEXT {cid} (keeping majority of {len(runs)})",
              flush=True)
    new = {"id": cid, **{kk: vv for kk, vv in got.items()
                         if kk not in ("swf_volatile", "swc_volatile")},
           ("swc_volatile" if tool == "compc" else "swf_volatile"): volatile,
           **({"link_sizes_masked": True} if mask_sizes else {}),
           **({"catalog_scripts_sorted": True} if sort_scripts else {}),
           "bless_runs": len(runs),
           "coverage_new_lines": k["new_lines"],
           "coverage_new_branches": k["new_branches"],
           "forced_diagnostic": bool(k.get("forced"))}
    if check:
        fp_path = root / "cases" / cid / "fingerprint.json"
        old = json.loads(fp_path.read_text())
        check_ok = True
        if tool == "compc":
            names_only = bool(old.get("swc_volatile")) or volatile
            check_new = dict(new, swc_bytes=None, bless_runs=None,
                             swc_volatile=None)
            check_old = dict(old, swc_bytes=None, bless_runs=None,
                             swc_volatile=None)
            # SWC-MASKED-BODY mirror (Rust `compare_swc`): a stored
            # masked digest replaces the entry-size compare for that
            # entry; volatile cases compare entry names only (sizes
            # and digests ignored); an absent masked field reads as
            # an empty map. Fresh-only digests are not judged (the
            # comparator reads only the stored field).
            old_masked = old.get("swf_masked_sha256") or {}
            new_masked = new.get("swf_masked_sha256") or {}
            check_ok = names_only or all(
                new_masked.get(name) == digest
                for name, digest in old_masked.items())
            check_new.pop("swf_masked_sha256", None)
            check_old.pop("swf_masked_sha256", None)
            if names_only:
                check_new["swc_entries"] = [
                    {"name": e["name"], "size": 0}
                    for e in check_new["swc_entries"]]
                check_old["swc_entries"] = [
                    {"name": e["name"], "size": 0}
                    for e in check_old["swc_entries"]]
            else:
                # Catalog size rule (mirrors Rust `compare_swc`):
                # `catalog.xml` size is spelling-dependent, so a
                # stored `catalog_sha256` replaces the size check.
                catalog_masked = old.get("catalog_sha256") is not None
                for check in (check_new, check_old):
                    check["swc_entries"] = [
                        {"name": e["name"],
                         "size": 0 if (e["name"] in old_masked or
                                       (catalog_masked and
                                        e["name"] == "catalog.xml"))
                         else e["size"]}
                        for e in check["swc_entries"]]
        else:
            names_only = bool(old.get("swf_volatile")) or volatile
            check_new = dict(new, swf_bytes=None, bless_runs=None,
                             swf_volatile=None)
            check_old = dict(old, swf_bytes=None, bless_runs=None,
                             swf_volatile=None)
            if names_only:
                check_new["swf_tags"] = [[t[0], 0] for t in check_new["swf_tags"]]
                check_old["swf_tags"] = [[t[0], 0] for t in check_old["swf_tags"]]
                check_new["swf_abc_sha256"] = None
                check_old["swf_abc_sha256"] = None
            elif isinstance(old.get("swf_abc_sha256"), list):
                # Tier A mirror (Rust runner): with hashes present,
                # DoABC tag sizes are not compared, and hash order
                # inside a frame segment is producer-incidental
                # (FRAME-DOABC-ORDER multiset view).
                for check in (check_new, check_old):
                    check["swf_tags"] = [
                        [t[0], 0 if t[0] == "DoABC" else t[1]]
                        for t in check["swf_tags"]]
                check_new["swf_abc_sha256"] = frame_hash_segments(
                    check_new["swf_tags"], check_new["swf_abc_sha256"] or [])
                check_old["swf_abc_sha256"] = frame_hash_segments(
                    check_old["swf_tags"], check_old["swf_abc_sha256"] or [])
        if check_new != check_old or not check_ok:
            print(f"MISMATCH {cid}", flush=True)
            return 1
        print(f"ok {cid}", flush=True)
        return 0
    dest = root / "cases" / cid
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(manifest["_root"] / cid, dest)
    (dest / "fingerprint.json").write_text(
        json.dumps(new, indent=1) + "\n")
    print(f"blessed {cid} exit={got['exit']}"
          + (" volatile" if volatile else ""), flush=True)
    return ((cid, " ".join(new["command"]),
             f"cases/{cid}/fingerprint.json", k["new_lines"]))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--ids", default="")
    ap.add_argument("--jobs", type=int, default=4)
    args = ap.parse_args()
    root = pathlib.Path(__file__).resolve().parent.parent
    kept_doc = json.loads((root / "kept.json").read_text())
    kept = {k["id"]: k for k in kept_doc["kept"]}
    only = set(args.ids.split(",")) if args.ids else None
    rows: list[tuple] = []
    bad = 0
    with tempfile.TemporaryDirectory(prefix="regen-ls-") as regen:
        cand_root = pathlib.Path(regen) / "candidates"
        manifest = {c["id"]: c for c in generate.emit(cand_root)}
        manifest["_root"] = cand_root
        with tempfile.TemporaryDirectory(prefix="rebless-ls-") as tmp:
            todo = [cid for cid in kept if not only or cid in only]
            if args.jobs <= 1:
                results = [bless_one(cid, kept[cid], manifest,
                                     pathlib.Path(tmp), root, args.check)
                           for cid in todo]
            else:
                import concurrent.futures as _fut
                with _fut.ThreadPoolExecutor(
                        max_workers=args.jobs) as pool:
                    futs = {pool.submit(
                        bless_one, cid, kept[cid], manifest,
                        pathlib.Path(tmp) / f"w-{cid}", root,
                        args.check): cid for cid in todo}
                    ordered = {futs[f]: f.result()
                               for f in _fut.as_completed(futs)}
                results = [ordered[cid] for cid in todo]
            for res in results:
                if args.check:
                    bad += res
                else:
                    rows.append(res)
    if not args.check:
        merged: dict[str, tuple] = {}
        tsv_path = root / "cases.tsv"
        if args.ids and tsv_path.exists():
            for line in tsv_path.read_text().splitlines()[1:]:
                if line.strip():
                    parts = line.split("\t")
                    merged[parts[0]] = (parts[0], parts[1], parts[2], int(parts[3]))
        for r in rows:
            merged[r[0]] = r
        tsv = "id\tcommand\tfingerprint\tcover_lines\n" + "".join(
            "%s\t%s\t%s\t%d\n" % merged[k] for k in sorted(merged))
        tsv_path.write_text(tsv)
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
