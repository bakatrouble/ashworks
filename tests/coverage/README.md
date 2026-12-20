# Reference-compiler coverage with JaCoCo

Measures line and branch coverage of the binary reference compiler
(`$FLEX_HOME`, never ant-built, never modified) over the blessed corpus
plus the AS3 samples, using the JaCoCo agent and CLI.

## Prerequisites

- A JVM that runs this SDK. Verified with `-version` on this box (all four
  run `bin/mxmlc` correctly; `java-8` is the pinned default because it is
  contemporary with the 2017 SDK):
  - `/usr/lib/jvm/java-8-openjdk/jre/bin/java` — 1.8.0_514 (default)
  - `/usr/lib/jvm/java-11-openjdk/bin/java` — 11.0.33.1
  - `/usr/lib/jvm/java-17-openjdk/bin/java` — 17.0.21.1
  - `/usr/lib/jvm/java-21-openjdk/bin/java` — 21.0.13.1
- JaCoCo (none was installed on this box: no `~/.m2`, no system package).
  Official release page: <https://www.jacoco.org/jacoco/> — used 0.8.16
  (2026/10/24), downloaded from the page's Maven link into
  `~/tmp/coverage/jacoco-0.8.16` (override with `JACOCO_HOME`).
- The binary SDK jars carry `LineNumberTable` (checked with
  `javap -v -cp $FLEX_HOME/lib/mxmlc.jar flex2.tools.Mxmlc`, same for
  `asc.jar`), so line and branch coverage both work.

## Files

- `mxmlc-jacoco.sh` — wrapper: `<exec-destfile> [mxmlc args...]`. Replays
  the stock `bin/mxmlc` launch (same VMARGS) on the pinned JVM with
  `-javaagent:...=destfile=<exec>,append=false` inline. No `JAVA_TOOL_OPTIONS`
  (keeps compiler stdout/stderr clean) and no SDK modification.
- `measure.sh` — the reproducible entry point (see below).
- `summarize.py` — stdlib-only rollup: JaCoCo CSV + XML → `baseline.csv`
  and Markdown tables. PEP 723 style (`uv run --script` ready, no extra
  dependencies), under 400 lines.
- `baseline.csv` — the checked-in machine-readable per-package rollup.
- `coverage_toolkit.py` + `toolkit/` — reachability-guided coverage
  toolkit: shared keep/reject runner, branch/cost-ranked gap reports,
  deterministic mutations, bytecode trigger inventories, pairwise option
  matrices, and closure refresh with evidenced exclusions. See
  `docs/workflow/coverage-toolkit.md`.

## Usage

```sh
# Full baseline: 50 corpus cases + 42 AS3 samples (defaults).
# Prints the baseline.csv path on the last stdout line.
tests/coverage/measure.sh

# Subsets (a directory of .as/.mxml cases, or a corpus file):
tests/coverage/measure.sh --cases ~/tmp/flex-samples/as3 --exec-dir /tmp/cov/exec --out /tmp/cov
tests/coverage/measure.sh --corpus tests/corpus.tsv
```

Env overrides: `FLEX_HOME`, `FLEX_SDK_SRC`, `FLEX_SAMPLES_DIR`,
`JACOCO_HOME`, `JAVA_COV`.

## What a run does

1. Per corpus row (`tests/corpus.tsv`, skipping `#` comments): copies the
   SDK source by basename into a fresh workdir and runs, from that workdir,
   `mxmlc -link-report=... -output=... <base>` — exactly the
   `tests/collect_blessed.sh` invocation — under the agent, one
   `cov/exec/<tag>.exec` under the temp dir per case.
2. Per `.as`/`.mxml` sample: stages the file in a fresh workdir. A `.as`
   file declaring exactly one public class/interface is additionally copied
   under `<Class>.as` and compiled by that name (mxmlc requires filename
   == classname); `import com.adobe.test.*` (and sibling-package) imports
   are satisfied from sibling samples staged under package directories.
3. Captures exit code plus raw and normalized (same `norm()` as
   `collect_blessed.sh`) stdout/stderr hashes in `<out>/runs.tsv`.
4. Merges all exec files (`jacococli merge`) and renders the report
   (`jacococli report`) over the compiler jars
   (`mxmlc asc fxgutils swfutils flex-compiler-oem flex-messaging-common
   copylocale digest fcsh optimizer swcdepends`; third-party forks, the
   debugger and locale bundles excluded) with the matching
   `modules/*/src/java` roots as sources: full per-class CSV
   (`<out>/jacoco.csv`), XML (`<out>/jacoco.xml`) and browsable HTML
   (`<out>/html`, stays in scratch, never in the repo).
5. Rolls up to `tests/coverage/baseline.csv` and prints its path.

Full results and interpretation live in
`docs/workflow/coverage-baseline.md`.
