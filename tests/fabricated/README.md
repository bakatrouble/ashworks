# Fabricated parity corpus

Area inputs the reference never ships: small generated programs that cover
Java compiler lines the blessed corpus misses. Nine areas (`as3`,
`cli-config`, `css-media`, `link-swc`, `mutation`, `mxml`, `i18n`, `theme`,
`optimizer`), 580 cases total. Reference fingerprints are read-only; the port is measured against
them. Details per area: `docs/workflow/fabricated-<area>.md`; latest
headline: `docs/workflow/fabricated-parity.md`.

## CI-ready commands

```sh
# Full parity run (release build + adaptive parallel — default
# clamp(nproc-4, 8, 24) workers — 120 s per-case timeout).
# Exit 0 always; writes per-case JSON lines to the report path.
tests/fabricated/run.sh

# Strict gate: fails on any divergence NOT listed in the allow-list.
# This is the CI parity gate.
FABRICATED_STRICT=1 tests/fabricated/run.sh
```

`run.sh` flags (or the `FABRICATED_*` env equivalents):

```sh
tests/fabricated/run.sh --jobs 16 --timeout 120            # faster box
tests/fabricated/run.sh --old-goldens                      # pre-coverage 497 only
tests/fabricated/run.sh --filter as3                       # one area only
tests/fabricated/run.sh --filter mxml --strict             # gate one area
tests/fabricated/run.sh --report /tmp/ci-fab.jsonl         # custom report
```

By default runs cover all 580 cases, including the coverage-added synthetic
inputs; `--old-goldens` (or `FABRICATED_OLD_GOLDENS=1`) restricts to the
pre-coverage 497 list in `tests/fabricated/old-goldens.tsv`.

Environment overrides: `FABRICATED_JOBS`, `FABRICATED_TIMEOUT_SECS`,
`FABRICATED_STRICT`, `FABRICATED_FILTER`, `FABRICATED_REPORT`,
`ASH_CLASSIC` (port multicall binary under test; default `target/release/ashworks-compat`),
`FLEX_HOME` (reference SDK; default
`/home/user/Applications/apache-flex-sdk-4.16.1-bin`).

Parallelism is dynamic (workers pull cases from a shared queue). A larger
future speedup — running cases in-process instead of one `ashworks-compat`
subprocess per case — is separate work, deliberately not done here.

```sh
# Re-verify reference fingerprints (needs the binary SDK + Java 8; never
# ant-builds, never writes ports). One per area, or all nine:
for a in as3 cli-config css-media link-swc mutation mxml i18n theme optimizer; do
  tests/fabricated/$a/rebless.sh --check
done
```

Report schema (`--report` file, one JSON object per line): `id`, `area`,
`status` (`match` | `diverge` | `crash` | `timeout`), `kind`
(first-divergence kind: `exit-code`, `diagnostics-text`,
`diagnostics-presence`, `tag-stream`, `size`, `link-report`,
`dump-config`, `unsupported-tool`, `crash`, `timeout`), `detail` (first
difference, paths masked, numbers squashed), plus the additive
`swf_divergence` and `link_divergence` fields (exact first-difference
texts; empty when not applicable) and `elapsed_ms` (per-case wall-clock
milliseconds; ignored by `check-parity.py`).

`tests/fabricated/known-divergences.tsv` (`id<TAB>reason`) is subtracted
before the strict gate fails. Entries must cite reference-run evidence
(JDK version, date, command); reference-side JVM noise is allow-listed,
never reworded into the port.

## Gates, baselines, and merging stacks

```sh
# Full gates (bash-only): layout, fmt, clippy, nextest, fabricated
# parity, then a zero-loss check against the baseline report. Every run
# preserves its log and report under /tmp/opencode/gates-<run-id>/ and
# links the newest report to /tmp/opencode/fabricated-report.jsonl.
bash scripts/gates.sh

# Merge a reviewed commit only after the full gate passes on the
# candidate merge in a scratch worktree; master advances only on success.
bash scripts/merge-stack.sh <commit>
```

The baseline (`$FABRICATED_BASELINE`, default
`/tmp/opencode/fabricated-baseline.jsonl`) is the report of the last
verified master. `scripts/check-parity.py BASELINE CURRENT` fails when a
baseline-matching case diverges or disappears, and prints gains and
divergence-kind changes. Seed or refresh it by copying a verified report
there. Run one candidate at a time (shared target dir).

Opt-in triage: `FABRICATED_REF_DIFF=1` runs the reference compiler for
link-report divergences and records the first differing canonical line
in the report's `link_divergence` field (verdicts unchanged):

```sh
jq -r 'select(.kind=="link-report" and .link_divergence!="") | "\(.id)\t\(.link_divergence)"' /tmp/opencode/fabricated-report-<stamp>-<pid>.jsonl   # path printed by run.sh's report line; pass --report to choose it
```

One report per multi-slice lane chunk carries: base and final commits,
the run-specific report path, `check-parity` gains/losses/kind changes,
and precise pins for blockers owned by other lanes.

## Adding cases

Each area keeps its generator (`<area>/gen/`, stdlib-only Python, every
file under 400 lines) and its index (`<area>/cases.tsv`: id, command,
fingerprint, coverage delta). New inputs must add measured reference
coverage or a new diagnostic class, reproduce byte-exactly under
`rebless.sh --check`, and keep every file under the repo layout cap
(`python3 -I scripts/check-layout.py`).
