# Decompiler guide

`ffdec` decompiles SWF files three ways (see the
[ffdec](tools/ffdec.md) page for the verified hello-world outputs):
`check` validates every ABC method body, `export-as3` writes plain
`.as` sources, and `decompile` writes a loose XFL project
directory (`DOMDocument.xml`, `PublishSettings.xml`,
`META-INF/metadata.xml`, `scripts/`). The XFL output is the project
format this repository's compiler consumes; binary `.fla` writing
is out of scope.

## Round-trip goal and limits

The decompiler's goal is a complete XFL project — timeline,
library assets, frames, and scripts — that recompiles with this
repository's compiler to a behaviorally equivalent SWF. That is a
goal, not a guarantee for every input: complex SWFs can still hit
known limits (below). Opt-in `--deobfuscate` (code) and
`--rename-identifiers` (identifier names) are accepted by the
binary.

`--heuristic-local-names` trades the synthetic `_loc{reg}_` names
for heuristic ones (`count`, `event`, `result`, loop counters);
it only affects readability of unnamed locals.

## Corpus-measured results (from repo measurement doc)

`docs/workflow/decompiler-corpus-gaps.md` records a 2026-12-18
measurement over the Flashpoint Ultimate corpus (22,689 `.swf`
files) using `ffdec check` (container parse + every ABC method
body, `--threads 4`, 60s per-file cap). Final tallies:

| status | files |
|---|---|
| ok | 4,420 |
| no-abc (parses, zero DoABC — mostly AS1/AS2) | 18,085 (79.7%) |
| body-errors | 32 |
| parse-error | 92 |
| timeout | 49 |
| cli-error | 11 |

Caveats recorded in that document, worth repeating here: most
`ok`/`no-abc` verdicts were measured with an earlier binary and
only the errored files were re-run on the final one, and `check`
does not detect pack-rendering/script-source defects (a file can
pass `check` yet render imperfect AS3). Total bodies attempted:
2,915,638.

Known failure clusters from the same measurement: index-out-of-
bounds panics in graph building (including repeat-until-cap panic
loops in `goto_processing`/`make_graph`), scope-stack index
failures, unknown-opcode stack counts, native stack-overflow
aborts on deeply recursive inputs, silent hangs, and container
rejects that may be truncated/corrupt corpus files rather than
decompiler gaps. The measurement doc names reproducing corpus
files per cluster; consult it before reporting a decompile failure
as new.

## Practical tips

- Start with `ffdec check <file>` (add `--json` for machine
  consumption, `-v` for every sloppy-ABC warning) before a full
  decompile.
- Use `--threads 1` for a deterministic single-threaded run when
  reproducing a failure; results are identical but timing differs.
- Validate output with [`swf-inspect`](tools/swf-inspect.md) and
  [`abc-verify`](tools/abc-verify.md) after recompiling.
