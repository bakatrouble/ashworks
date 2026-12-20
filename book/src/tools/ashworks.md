# ashworks — the modern command line

Cargo binary: `ashworks` (version `0.1.0`). Compilation is delegated to
the classic `mxmlc`/`compc` pipelines, so diagnostics, exit codes,
and SWF output match an equivalent classic invocation.

```text
$ ashworks --help
Usage: ashworks <COMMAND>
Commands:
  build           Compile target(s) to SWF(s) (the mxmlc compile path)
  check           Run the full diagnostic pipeline without writing outputs
  dump-config     Write the effective configuration dump for an invocation
  library         Build a library (.swc) (the compc compile path)
  convert-config  Convert layered flex-config.xml file(s) to ashworks.toml
  completions     Print shell completions for ashworks to stdout
  inspect         Dump or semantically diff SWF/SWC files (magic-byte detection)
  verify          Verify the ABC units inside SWF files
```

## Verified examples

```sh
ashworks build --flexlib "$FLEX_HOME/frameworks" --output HelloFlex.swf Hello.as
ashworks check --flexlib "$FLEX_HOME/frameworks" Hello.as
ashworks library --flexlib "$FLEX_HOME/frameworks" \
             --source-path . --include-classes Greeter --output lib2.swc
```

All executed: `build`/`library` print `Loading configuration file …`
plus the output path and size (exit 0); `check` prints only the
`Loading …` line and writes nothing (exit 0).

```sh
ashworks dump-config --flexlib "$FLEX_HOME/frameworks" \
                 --output dump.txt Hello.as
```

Verified (exit 0): prints `Writing configuration dump to dump.txt`
and then **proceeds to compile** (`Hello.swf` is written too) — the
dump is an extra artifact, not a dry run.

```sh
ashworks completions bash > ashworks.bash   # also: elvish, fish, powershell, zsh
```

Verified: prints a `_ashworks()` completion function generated from the
command-line definition.

```sh
ashworks convert-config --convert-config "$FLEX_HOME/frameworks/flex-config.xml" \
                    --output converted.toml
```

Verified on the bin SDK `flex-config.xml` (exit 0): variables that
have no `ashworks.toml` representation are reported as warnings
(`… Warning: unsupported configuration variable 'compiler.as3' is not
representable in ashworks.toml and was omitted`) and a header comment in
the output records how many were omitted. `--convert-main` /
`--convert-kind` name the single emitted `[[target]]`.

## Shared options

`build`, `check`, `dump-config`, and `library` share the option
surface — run `ashworks build --help` for the generated list. Groups:

- Environment/config: `--flexlib`, `--configname`, `--load-config`
  (repeatable), `--project`, `--no-project`.
- Paths: `--source-path`, `--library-path`,
  `--external-library-path`, `--locale`, `--theme`, `--namespace`.
- Inclusion: `--externs`, `--includes`, `--include-libraries`,
  `--include-resource-bundles`, `--runtime-shared-library-path`,
  `--runtime-shared-libraries`, `-o/--output`, `--target-player`.
- Build toggles: `--debug`, `--optimize`, `--strict`, `--warnings`,
  `--jobs`/`-j` (port-only; absent = 1 worker, bare = available
  parallelism), `--link-report`, `--diagnostics-format`
  (`text|json|sarif`), `--diagnostics-output`, and `--target`
  (repeatable multi-target specs `<source>[=<output>]`).

## Inspect: SWF/SWC dump and diff

`ashworks inspect` merges the former `swf-inspect` and
`swc-inspect` binaries (there are no separate inspect binaries).
`dump`/`diff` auto-detect SWF vs SWC by magic bytes
(`FWS`/`CWS`/`ZWS` vs `PK` zip); the explicit `swc` forms stay as
aliases. `ashworks inspect --help` documents the full surface:

```text
ashworks inspect dump <file.swf> [--tags] [--abc] [--abc-symbolic] [--json]
ashworks inspect diff <a.swf> <b.swf> [--json]
ashworks inspect linked <report.xml> [--root <def>]...
ashworks inspect linked <before.xml> <after.xml> [--root <def>]...
ashworks inspect swc dump <file.swc> [--json]
ashworks inspect swc diff <a.swc> <b.swc> [--json]
```

`dump` lists the tag stream and, for DoABC/DoAbc2, an ABC header
summary plus per-method body sizes (`--tags`/`--abc` select one
section, `--abc-symbolic` prints the order-independent symbolic
rendering, `--json` the structured dump). `diff` compares two
files semantically — volatile fields (ProductInfo build/date,
Metadata `<dc:date>`, DebugId, EnableDebugger, file
length/compression) are canonicalized first — and reports the
first tag divergence plus, for differing ABC, the first differing
method body. Exit 0 = equal/ok, 1 = different, 2 = error.
`linked` analyzes a saved `-link-report` XML (why-linked chains,
size rollups, and a before/after size delta with two files).

## Verify: ABC verifier

`ashworks verify <file.swf>...` merges the former `abc-verify`
binary. Each finding prints as
`<file>: unit <unit> tag <tag>: <check> — <detail>`, followed by a
`findings: <n>` summary line. Exit codes: 0 = no findings,
1 = findings present, 2 = error (no files named, unreadable input,
or malformed SWF/ABC). Unlike the former binary,
`ashworks verify --help` prints real help and exits 0.

```console
$ ashworks verify Hello.swf
findings: 0
```

## Legacy-tool subcommands

The former standalone `asformat`/`aslint`/`digest`/`fontswf`/
`swcdepends` binaries live on as subcommands (no separate
binaries): `ashworks fmt` (alias `format`), `ashworks lint`,
`ashworks digest`, `ashworks font` (alias `fontswf`) and
`ashworks deps` (alias `swcdepends`). `fmt`/`lint` take the
standalone tools' clap flag surface verbatim. `digest`/`font`/
`deps` take modern GNU spellings (each `--help` lists them,
with `--json` modes beside them), and legacy argv — single-dash
or dotted spellings, `+token` definitions, `-help`/`-version`
triggers, the full `swcdepends` configuration surface —
forwards verbatim to the tool libraries with the former
binaries' output and exit codes. See the
[fmt](asformat.md), [lint](aslint.md), [digest](digest.md),
[fontswf](fontswf.md) and [swcdepends](swcdepends.md) pages.

## Projects: ashworks.toml

`ashworks build --project ashworks.toml` (or bare `ashworks build` in a
directory whose `ashworks.toml` is discovered by walking up from the
cwd) builds the declared targets. Precedence: explicit CLI flags
beat `ashworks.toml`, which beats the `flex-config.xml` layers.
`--no-project` disables auto-discovery (it is never forwarded to
the pipeline).

Schema (from `bin/ashworks/src/flex/project/schema.rs`): top-level
tables `[project]`, `[compiler]`, and `[[target]]` entries.

- `[project]`: `name`, `flexlib`, `configname`.
- `[[target]]`: `name`, `kind` (`application` default, `library`,
  or `xfl`), `main` (required), `output`, `compiler` (per-target
  overrides).
- `[compiler]` / target `compiler` keys include `source-path`,
  `library-path`, `external-library-path`, `locale`, `theme`,
  `namespace`, `load-config`, `include-libraries`,
  `include-resource-bundles`, `runtime-shared-library-path`,
  `runtime-shared-libraries`, `rsl-domain`, `defines`, `externs`,
  `includes`, `keep-as3-metadata`, `frames` (`{label, classes}`),
  `target-player`, `swf-version`, `debug`, `optimize`, `strict`,
  `accessible`, `use-network`, `warnings`,
  `show-actionscript-warnings`, `show-binding-warnings`,
  `show-deprecation-warnings`, `keep-generated-actionscript`,
  `static-link-runtime-shared-libraries`,
  `include-inheritance-dependencies-only`, `benchmark`,
  `resource-bundle-list`, `default-size`,
  `default-background-color`, `default-frame-rate`,
  `default-script-limits`, `jobs`, `link-report`,
  `diagnostics-format`, `diagnostics-output`.
- Unknown keys are hard errors naming the key and its position.
  Relative path values (`main`, `output`, `flexlib`, source/library
  paths, theme, load-config) resolve against the project file's
  directory, not the cwd. Values containing `{...}` tokens
  (`{locale}`, `${flexlib}`, `{playerglobalHome}`) pass through to
  the driver's own expansion.

Verified project example:

```toml
[project]
name = "demo"
flexlib = "/path/to/apache-flex-sdk-4.16.1-bin/frameworks"

[[target]]
name = "app"
kind = "application"
main = "Hello.as"
output = "out/Hello.swf"
```

```sh
mkdir -p out
ashworks build --project ashworks.toml   # or just: ashworks build
```

Executed: exit 0, `Loading configuration file …` + the `out/Hello.swf`
path/size line; bare `ashworks build` in the same directory behaves
identically (auto-discovery). Without the `mkdir -p out`, the same
command fails with exit 2 and
`Error: cannot write '…/out/Hello.swf': No such file or directory`
(verified) — create output directories first.


## XFL projects

`ashworks build` and `ashworks check` accept an XFL project as the
target: a `.xfl`/`.fla` archive, or a loose directory carrying
`DOMDocument.xml` (the shape `ash-decompiler decompile` emits). Three
ways to name it:

```sh
ashworks build --output Tiny.swf path/to/Tiny.xfl   # archive or loose dir
(cd path/to/Tiny.xfl && ashworks build)              # bare, inside the package dir
```

Bare `build`/`check` inside an XFL directory compile that
directory when no `ashworks.toml` is in play (a discovered
`ashworks.toml` wins). In a project file, declare the target
explicitly:

```toml
[[target]]
name = "tiny"
kind = "xfl"
main = "Tiny.xfl"
output = "tiny-out.swf"
```

`kind = "xfl"` requires `main` to be an XFL package (archive
extension, or a directory containing `DOMDocument.xml`); other
mains fail at the project layer with that diagnostic.
`kind = "application"` with an XFL `main` also compiles (the
pipeline detects XFL targets), but `xfl` is the declared form.
`ashworks library` has no XFL input.

Publish settings from the package apply to the SWF header and
timeline generation: stage size, frame rate, and background
come from `DOMDocument.xml`; SWF version and compression from
`PublishSettings.xml`; `AS3Strict` (Animate/FFDec write `0` or
`2` — bit 1 is strict mode) and `OmitTraceActions` (authored
`0` keeps `trace()` calls, `1` strips proven-global ones)
override emitter defaults when authored. `--jobs` bounds
package symbol resolution (absent = a pool of one worker).

One boundary: XFL `DOMFontItem` entries carry a font name and
embed ranges only, no glyph outlines. Static text in a library
font that the compile host cannot resolve from system fonts
is dropped (its placement is skipped) rather than failing the
build; resolvable faces embed as authored. Non-library
unresolved faces still error.

Verified: a small timeline fixture (scripted symbol + shape)
built with `ashworks build` runs under the vendored headless
Ruffle (`ruffle --headless`): the frame-script `trace("hi")`
prints and the movie goes quiescent (exit 0). The sample
round-trip (`ash-decompiler decompile` output -> `ashworks build`) is
covered by a sample-gated equivalence test in the `ashworks` CLI tests
(header vs the original SWF, character-kind counts vs the
reachable model, ABC decode) — it runs when the sample
decompile is present on disk.
