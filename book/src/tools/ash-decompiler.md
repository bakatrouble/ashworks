# ash-decompiler — SWF decompiler

Cargo binary: `ash-decompiler` (in `bin/decompiler`, LGPL-3.0-or-later). A
port of FFDec's `ffdec_lib` decompiler: `ash-decompiler --help` prints:

```text
Usage: ash-decompiler <COMMAND>
Commands:
  decompile   Decompile a SWF to a loose XFL project directory
  check       Validate a SWF by decompiling every ABC method body
  export-as3  Export all AS3 scripts of a SWF as .as files
```

## Verified examples

On `Hello.swf` from the [Quickstart](../quickstart.md):

```console
$ ash-decompiler check Hello.swf
check: ok file=Hello.swf bytes=550 bodies=3 failures=0 warnings=0
$ ash-decompiler check --json Hello.swf
{"file":"Hello.swf","bytes":550,"status":"ok","bodies":3,"warnings":0,"warning_kinds":{},"failures":[]}
$ ash-decompiler export-as3 Hello.swf --output scripts
exported 1 AS3 file(s) to scripts
$ ash-decompiler decompile Hello.swf --output hello-xfl
decompiled Hello.swf -> hello-xfl (timelines: 1, symbols: 0)
```

Verified trees: `scripts/Hello.as`;
`hello-xfl/{DOMDocument.xml, PublishSettings.xml, META-INF/metadata.xml, scripts/Hello.as}`.
All exit 0. `check --json` emits exactly one JSON object line.

## Options

- `--threads <N>` (`decompile`, `check`, `export-as3`): worker
  threads for the batch/parallel seams; **0 or omitted** = available
  parallelism capped at 16, **1** = a pool of one worker (every
  seam always runs on a pool; there are no sequential fallback
  paths). Results are identical for every value.
- `--heuristic-local-names` (`decompile`, `export-as3`): name
  unnamed AS3 locals heuristically (loop counters, type-based
  names, `count`, `event`, `result`) instead of the default
  synthetic `_loc{reg}_` names. Opt-in; off by default.
- `--rename-identifiers[=typenumber|randomword|heuristic]`
  (`decompile`, `export-as3`): rename invalid (obfuscated)
  identifiers at load through one consistent name map
  (constant-pool strings, multinames, namespaces,
  SymbolClass names, place-object names), output only.
  Bare flag = `typenumber` (Java `typeNumber`);
  `randomword` is deterministic `fooString`-shaped names;
  `heuristic` derives readable names from SWF evidence
  (superclass, `[Embed]` stems, field types, event
  handlers, getter/setter pairs) with numbered fallback.
  Opt-in; off by default (exports unchanged).
- `--rename-map <FILE>` (`decompile`, `export-as3`): write
  the applied rename map as a JSON object
  (`{"old":"new",...}`) for review/override. Requires
  `--rename-identifiers`.
- `-v, --verbose`: print every sloppy-ABC warning one per line to
  stderr.
- `--progress` (`decompile`): show progress on stderr during the
  XFL conversion phases (load, fonts, media, symbols with a
  `K/N` count, timelines, scripts, writing). On a TTY this is
  an indicatif multi-bar display (one spinner per phase plus a
  counted symbols bar with ETA, refreshed by a ticker thread
  polling atomic counters — the conversion pool is never
  blocked by rendering); on a TTY it is on by default. When
  stderr is piped it stays silent unless `--progress` is given,
  in which case throttled plain lines are printed (one per
  phase, symbols at 5% steps). The final stdout line is
  unchanged either way. With `FFDEC_PROFILE` set, `decompile`
  additionally prints a per-phase wall/CPU timing table
  (`ffdec-profile: … wall=…s cpu=…s`) to stderr at the end.
- `--output <DIR>` (`decompile`, `export-as3`, required): output
  directory, created if needed. `decompile` produces a loose XFL
  project directory (not a binary `.fla`).

## Planned / unverified

- `--deobfuscate[=remove-dead-code|remove-traps]`
  (`decompile`, `export-as3`): deobfuscate code on export
  (bare flag = `remove-traps`). Opt-in; off by default.
- Recompiling the emitted XFL back to SWF works with the modern
  `ashworks` bin: `ashworks build <project.xfl>` (see [ashworks](ashworks.md),
  "XFL projects"). Verified on a small timeline fixture (runs
  under headless Ruffle, frame-script trace observed) and on a
  large sample decompile (equivalence test in the `ashworks` CLI tests:
  header vs the original SWF, character-kind counts vs the
  reachable model, ABC decode). Limits remain: static text in
  library fonts the compile host cannot resolve is dropped
  (XFL carries no glyph outlines), and whole-SWF AS3 packs in
  `scripts/` are emitted but not yet consumed by the linker.
  See the [Decompiler guide](../decompiler-guide.md) for scope
  and the corpus-measured limits before relying on a
  round-trip for a given input.
