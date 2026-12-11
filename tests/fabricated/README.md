# Fabricated parity corpus

Area inputs the reference never ships: small generated programs that cover
Java compiler lines the blessed corpus misses. Six areas (`as3`,
`cli-config`, `css-media`, `link-swc`, `mutation`, `mxml`), 497 cases
total. Reference fingerprints are read-only; the port is measured against
them. Details per area: `docs/workflow/fabricated-<area>.md`; latest
headline: `docs/workflow/fabricated-parity.md`.

## CI-ready commands

```sh
# Full parity run (release build + 8-way parallel, 120 s per-case timeout).
# Exit 0 always; writes per-case JSON lines to the report path.
tests/fabricated/run.sh

# Strict gate: fails on any divergence NOT listed in the allow-list.
# This is the CI parity gate.
FABRICATED_STRICT=1 tests/fabricated/run.sh
```

`run.sh` flags (or the `FABRICATED_*` env equivalents):

```sh
tests/fabricated/run.sh --jobs 16 --timeout 120            # faster box
tests/fabricated/run.sh --filter as3                       # one area only
tests/fabricated/run.sh --filter mxml --strict             # gate one area
tests/fabricated/run.sh --report /tmp/ci-fab.jsonl         # custom report
```

Environment overrides: `FABRICATED_JOBS`, `FABRICATED_TIMEOUT_SECS`,
`FABRICATED_STRICT`, `FABRICATED_FILTER`, `FABRICATED_REPORT`,
`MXMLC_CLI` (port binary under test; default `target/release/mxmlc-cli`),
`FLEX_HOME` (reference SDK; default
`/home/user/Applications/apache-flex-sdk-4.16.1-bin`).

```sh
# Re-verify reference fingerprints (needs the binary SDK + Java 8; never
# ant-builds, never writes ports). One per area, or all six:
for a in as3 cli-config css-media link-swc mutation mxml; do
  tests/fabricated/$a/rebless.sh --check
done
```

Report schema (`--report` file, one JSON object per line): `id`, `area`,
`status` (`match` | `diverge` | `crash` | `timeout`), `kind`
(first-divergence kind: `exit-code`, `diagnostics-text`,
`diagnostics-presence`, `tag-stream`, `size`, `link-report`,
`dump-config`, `unsupported-tool`, `crash`, `timeout`), `detail` (first
difference, paths masked, numbers squashed).

`tests/fabricated/known-divergences.tsv` (`id<TAB>reason`) is subtracted
before the strict gate fails. Entries must cite reference-run evidence
(JDK version, date, command); reference-side JVM noise is allow-listed,
never reworded into the port.

## Adding cases

Each area keeps its generator (`<area>/gen/`, stdlib-only Python, every
file under 400 lines) and its index (`<area>/cases.tsv`: id, command,
fingerprint, coverage delta). New inputs must add measured reference
coverage or a new diagnostic class, reproduce byte-exactly under
`rebless.sh --check`, and keep every file under the repo layout cap
(`python3 -I scripts/check-layout.py`).
