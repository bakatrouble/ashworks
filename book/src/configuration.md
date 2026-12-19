# Configuration

The classic compilers are configured by layered XML config files
plus command-line variables. The modern `flex` command layers
`flex.toml` projects on top. This chapter collects the resolution
rules that are visible from the tools' own help output.

## The flexlib and the default config

- `--flexlib <path>` names the frameworks directory. Without it:
  `application.home/frameworks`, else `$FLEX_HOME/frameworks`
  (`FLEX_HOME` gains the `frameworks` segment), else `"."`.
- `--configname <name>` (default `flex`) selects
  `${flexlib}/<name>-config.xml`. Shipped presets in a Flex SDK
  install: `flex`, `air`, `airmobile`. `amxmlc`/`acompc` inject
  `+configname=air` (see [amxmlc](tools/amxmlc.md)).
- `--load-config <filename>` (repeatable) names config files to
  load **instead of** the default `${flexlib}/${configname}-config.xml`.
- An optional `<main>-config.xml` next to the main source file is
  layered after those files.

Precedence, lowest to highest (from the `flex.toml` project layer
documentation in `docs/workflow/toml-project.md`): baked-in
defaults → config-file layers → `flex.toml` (`[compiler]`, then the
target's compiler table) → explicit CLI flags. List-valued options
concatenate across layers; scalar options are overridden by the
next layer that sets them.

## Variable spellings (classic tools)

Verified in `mxmlc -help syntax`:

- `-variable=value,value` and the GNU forms `--variable=value` /
  `--variable value` are both accepted; booleans may be bare
  (`-variable` = `=true`) or `-variable=false`; `-variable=` clears.
- A repeatable variable set with `-variable+=value` appends instead
  of replacing.
- Dotted names get a leaf alias when unique (for example
  `-source-path` for `-compiler.source-path`);
  `-help advanced aliases <text>` lists matches sorted by alias.
- `--` terminates named options; the remaining arguments are
  default arguments (file-specs where the tool has defaults).

## flex.toml projects

`flex build` auto-discovers the nearest `flex.toml` (current or
ancestor directory) when no `--project` is given and no file-spec
is passed; `--no-project` disables discovery. CLI flags beat the
project layer, which beats the XML layers. Relative paths in the
project file resolve against the project file's directory.
Unknown keys and type errors are reported with the offending key's
position. Schema details and a verified example are on the
[flex](tools/flex.md) page.

## Jobs and threads

Parallelism spellings differ per tool family (all verified from
`--help` output):

| Tool | Flag | Semantics |
|---|---|---|
| `mxmlc` / `compc` / `flex` | `-j`, `--jobs[=<n>]` (port-only) | absent = 1 worker; bare/auto = available parallelism |
| `asformat`, `aslint` | `--threads <N>` | 0/omitted = available parallelism capped at 16; 1 = sequential; results identical for every value |
| `ffdec` | `--threads <N>` | 0/omitted = available parallelism capped at 16; 1 = sequential |
| `flex.toml` | `jobs` key | integer, numeric string, or `"auto"` |

There are no sequential fallback paths in the parallel seams: work
is distributed over a pool with the requested worker count
(including a pool of 1). Structured diagnostics are available
through `--diagnostics-format text|json|sarif` and
`--diagnostics-output <file>` on the compiler commands, and
`--incremental-cache-dir` enables the port-only per-unit cache.
Separately, the SWC class-catalog cache (decoded `library.swf`
catalogs shared across compiles) is on by default — see
`FLEX_CATALOG_CACHE` below.

## Environment variables and tokens

- `FLEX_HOME`: SDK root; the flexlib is `$FLEX_HOME/frameworks`.
- `{playerglobalHome}` and `{airHome}` tokens in config expand from
  `env.properties` first, then the `PLAYERGLOBAL_HOME` / `AIR_HOME`
  environment variables; unresolved tokens are left verbatim and
  typically fail config loading with an `unable to open '…'` error
  (verified for `airglobal.swc`).
- `copylocale` and the launchers read `application.home` (the
  `FLEX_HOME` equivalent) to locate the SDK tree.
- SWC catalog cache (default on): compiled-library class catalogs
  are cached on disk keyed by the SHA-256 of each SWC, so repeat
  compiles against the same SDK skip the decode. Location, first
  match wins: `FLEX_CATALOG_CACHE_DIR` verbatim; then
  `<--incremental-cache-dir>/catalogs` when that flag is given;
  then `$XDG_CACHE_HOME/flex-sdk-rs/catalogs` (absolute paths
  only); then `$HOME/.cache/flex-sdk-rs/catalogs`. Corrupt or
  old-format entries miss and are rewritten; an unwritable or
  unresolvable location silently disables the disk layer (the
  in-memory cache still applies). Disable with
  `FLEX_CATALOG_CACHE=off` (`0`/`false`/`no` also work).
