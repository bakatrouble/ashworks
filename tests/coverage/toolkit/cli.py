"""CLI for the reachability-guided coverage toolkit."""
from __future__ import annotations

import argparse
import json
import pathlib

from . import common, guided, inventory, matrix, mutate, reachability


def _default_sources(repo_root: pathlib.Path = common.ROOT) -> list[pathlib.Path]:
    out = []
    for rel in ("tests/fabricated/cli-config/cases", "tests/coverage/cases"):
        path = repo_root / rel
        if path.is_dir():
            out.append(path)
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("reach", help="compute method-level reachability and gap reports")
    p.add_argument("--work-dir", type=pathlib.Path, default=pathlib.Path.home() / "tmp/coverage-toolkit/reach-work")
    p.add_argument("--out-dir", type=pathlib.Path, default=pathlib.Path.home() / "tmp/coverage-toolkit/reach")
    p.add_argument("--xml", type=pathlib.Path, help="JaCoCo XML to rank gaps against")
    p.add_argument("--exclusions", type=pathlib.Path)
    p.add_argument("--previous-summary", type=pathlib.Path)

    p = sub.add_parser("gaps", help="rank line/branch gaps with setup cost (refresh report)")
    p.add_argument("--reach-tsv", type=pathlib.Path, required=True)
    p.add_argument("--xml", type=pathlib.Path, required=True)
    p.add_argument("--out-dir", type=pathlib.Path, required=True)
    p.add_argument("--exclusions", type=pathlib.Path)
    p.add_argument("--previous-summary", type=pathlib.Path)

    p = sub.add_parser("refresh", help="recompute reachability closure then refresh gap report")
    p.add_argument("--xml", type=pathlib.Path, required=True)
    p.add_argument("--out-dir", type=pathlib.Path, required=True)
    p.add_argument("--work-dir", type=pathlib.Path, default=pathlib.Path.home() / "tmp/coverage-toolkit/reach-work")
    p.add_argument("--exclusions", type=pathlib.Path)
    p.add_argument("--previous-summary", type=pathlib.Path)

    p = sub.add_parser("run", help="run candidates with automatic keep/reject against reachable gaps")
    p.add_argument("--baseline-exec", type=pathlib.Path, action="append", required=True)
    p.add_argument("--candidates", type=pathlib.Path, required=True)
    p.add_argument("--out-dir", type=pathlib.Path, required=True)
    p.add_argument("--reach-tsv", type=pathlib.Path)
    p.add_argument("--keep-dir", type=pathlib.Path)
    p.add_argument("--port-bin", type=pathlib.Path)
    p.add_argument("--exclusions", type=pathlib.Path)
    p.add_argument("--refresh-out", type=pathlib.Path)
    p.add_argument("--timeout", type=int, default=300)

    p = sub.add_parser("mutate", help="generate deterministic mutants of existing cases")
    p.add_argument("--sources", type=pathlib.Path, action="append")
    p.add_argument("--out-dir", type=pathlib.Path, required=True)
    p.add_argument("--count", type=int, default=4)
    p.add_argument("--seed", default="coverage-mutate")
    p.add_argument("--max-sources", type=int)

    p = sub.add_parser("inventory", help="extract bytecode strings/switch keys and config variables")
    p.add_argument("--out-dir", type=pathlib.Path, required=True)

    p = sub.add_parser("matrix", help="generate pairwise option-matrix candidates")
    p.add_argument("--base-dir", type=pathlib.Path, default=common.ROOT / "tests/coverage/cases/base")
    p.add_argument("--out-dir", type=pathlib.Path, required=True)
    p.add_argument("--options-file", type=pathlib.Path)
    p.add_argument("--sources", type=pathlib.Path, action="append")
    p.add_argument("--max-options", type=int, default=24)

    args = ap.parse_args(argv)
    if args.cmd == "reach":
        reach_tsv = reachability.run_reach(args.work_dir)
        if args.xml:
            summary = reachability.build_gaps(reach_tsv, args.xml, args.out_dir,
                                              args.exclusions, args.previous_summary)
        else:
            summary = {"reach_tsv": str(reach_tsv)}
    elif args.cmd == "gaps":
        summary = reachability.build_gaps(args.reach_tsv, args.xml, args.out_dir,
                                          args.exclusions, args.previous_summary)
    elif args.cmd == "refresh":
        reach_tsv = reachability.run_reach(args.work_dir)
        summary = reachability.build_gaps(reach_tsv, args.xml, args.out_dir,
                                          args.exclusions, args.previous_summary)
    elif args.cmd == "run":
        summary = guided.run_guided(
            args.candidates, args.out_dir, args.baseline_exec,
            reach_tsv=args.reach_tsv, keep_dir=args.keep_dir, port_bin=args.port_bin,
            exclusions=args.exclusions, refresh_out=args.refresh_out, timeout=args.timeout,
        )
    elif args.cmd == "mutate":
        sources = args.sources or _default_sources()
        summary = mutate.generate_mutants(sources, args.out_dir, args.count,
                                          args.seed, args.max_sources)
    elif args.cmd == "inventory":
        summary = inventory.run_inventory(args.out_dir)
    else:
        if args.options_file:
            options = [ln.strip() for ln in args.options_file.read_text().splitlines() if ln.strip()]
        else:
            sources = args.sources or _default_sources()
            options = matrix.gather_options(sources)
        summary = matrix.generate_matrix(args.base_dir, args.out_dir, options, args.max_options)
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
