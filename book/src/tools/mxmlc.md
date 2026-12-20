# mxmlc — application compiler

Cargo binary: `ashworks-compat` (multicall; invoked as `mxmlc` via its link or the explicit `ashworks-compat mxmlc` form). Compiles one AS3 or MXML application to a
SWF, using the same configuration surface as the Java `mxmlc`.

## Synopsis

```sh
mxmlc [configuration options] [default arguments]
```

Configuration options use the Java spellings and are also accepted in
GNU form, for example `-output=Hello.swf`, `--output Hello.swf`, and
`-compiler.debug=true`. The default argument list is the file-spec
(the source file to compile); `--` terminates named options.

## Verified examples

```sh
export FLEX_HOME=/path/to/apache-flex-sdk-4.16.1-bin
mxmlc --flexlib "$FLEX_HOME/frameworks" -output Hello.swf Hello.as
mxmlc --flexlib "$FLEX_HOME/frameworks" -output Main.swf Main.mxml
```

Both were executed against the built binary: exit 0, with

```text
Loading configuration file …/frameworks/flex-config.xml
<absolute output path> (<n> bytes)
```

(See [Quickstart](../quickstart.md) for the full sources.)
`-output` is optional for `mxmlc`: when absent the output is derived
from the target name (`<target>.swf`).

The file-spec may also be an XFL project: a `.xfl`/`.fla`
archive or a loose directory carrying `DOMDocument.xml` (the
`ash-decompiler decompile` output shape) compiles its timelines to SWF
through the same pipeline; see [ashworks](ashworks.md), "XFL
projects", for the modern-front-end forms and publish-settings
handling.

## Help and version

Unlike the clap-based tools, `mxmlc` uses the Java `-help` interface
(exit 0):

```sh
mxmlc -help syntax      # general command-line syntax
mxmlc -help list        # list of basic configuration variables
mxmlc -help advanced    # also match advanced variables
mxmlc -version          # Version 4.16.1 build 20171115
```

`--help` is accepted and prints the `-help` keyword summary.
`-help list` (verified) starts with `-benchmark`,
`-compiler.accessible`, `-compiler.actionscript-file-encoding`, … —
use it as the authoritative variable list for this build. A help
keyword matches variable names, aliases, or description text; for
example `mxmlc -help advanced aliases foo` lists advanced variables
containing `foo`, sorted by alias.

## Common options

These are configuration variables, set as `-name=value` (booleans may
be bare `-name`, meaning `=true`, or `-name=false`; `-name=` clears):

| Option | Meaning |
|---|---|
| `-output <filename>` | Output SWF (derived from the target when absent) |
| `-load-config <filename>` | Config file layered over defaults (repeatable) |
| `-compiler.source-path [...]` | Source roots |
| `-compiler.library-path [...]` | SWC library paths |
| `-compiler.external-library-path [...]` | Compile-against SWCs (type-check only) |
| `-compiler.debug`, `-compiler.optimize`, `-compiler.strict` | Debug info, optimization, strict checking |
| `-target-player <version>`, `-swf-version <int>` | Player / SWF version |
| `-link-report <filename>` | Write a link report (for `ashworks inspect linked`) |

The full list is `-help list` output; the modern `ashworks` command
exposes the same surface as `--flags` (see [ashworks](ashworks.md), whose
`build --help` is generated from the shared definitions).

## Port-only additions

Verified in `ashworks build --help` (which forwards to this pipeline):
`-jobs` / `-j` (parallel workers; absent means 1, bare means
available parallelism), `--incremental-cache-dir`,
`--check` (diagnostics without writing outputs, also see
`ashworks check`), `--watch`, `--dump-config`, `--convert-config`, and
`--diagnostics-format` / `--diagnostics-output` (`text` default,
`json`, `sarif`). These have no Java counterpart.

## Notes

- Exit code 0 means success; configuration and compile errors exit 1
  with the reference-shaped diagnostics on stderr.
- Output bytes are semantically equivalent to the Java compiler's,
  not byte-identical (see
  [Differences from the Java tools](../differences-from-java.md)).
