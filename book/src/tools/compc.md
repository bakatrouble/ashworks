# compc — component (library) compiler

Cargo binary: `ashworks-compat` (multicall; invoked as `compc` via its link or the explicit `ashworks-compat compc` form). Compiles classes, sources, namespaces, and
resource bundles into a SWC library, using the same configuration
surface family as [mxmlc](mxmlc.md).

## Synopsis

```sh
compc [configuration options]
```

`-output` is **required** for `compc` (unlike `mxmlc`), and at least
one input kind must be specified: include-classes, include-sources,
include-namespaces, include-libraries, include-files, or
include-resource-bundles. Verified failure shapes (both exit 1 after
the banner):

```text
Error: configuration variable 'output' was not set
Error: nothing was specified to be included in the library
```

## Verified example

```sh
compc --flexlib "$FLEX_HOME/frameworks" \
      -source-path . -include-classes Greeter -output lib.swc
```

Executed against the built binary: exit 0, with the
`Loading configuration file …` line followed by
`<absolute output path> (<n> bytes)`. (`Greeter.as` is the small
class from the [Quickstart](../quickstart.md).)

Inspect the result with
[`ashworks inspect swc dump`](ashworks.md):

```sh
ashworks inspect swc dump lib.swc
```

Verified output includes the archive entries (`catalog.xml`,
`library.swf`), `versions: swc=1.2 flex=4.16.1 build=20171115`, and
a SHA-256 digest line for the library.

## Help and version

Verified behaviour of this build — read this before reaching for
`--help`:

- `compc --help` and `compc -help` (also `-help syntax` and
  `-help list`) print only the four-line banner
  (`Apache Flex compc (Component Compiler)`, version, copyright)
  and exit 0. There is no longer help text to capture.
- `compc -version` prints the version banner and exits 0.

For the full option surface, use the equivalent modern command's
generated help, which is built from the same definitions:

```sh
ashworks library --help
```

Verified `ashworks library` options include `--output` (required),
`--source-path`, `--library-path`, `--external-library-path`,
`--include-classes`, `--include-sources`, `--include-namespaces`,
`--include-resource-bundles`, `--include-file`, `--include-libraries`,
`--directory[=true|false]`, `--size-report`, `--link-report`,
`--diagnostics-output`, `--compute-digest`, `--debug`, and
`--strict`. The classic spellings (`-include-classes=…`,
`-source-path=…`) are accepted by `compc` itself.

## Notes

- `--directory` writes an SWC directory instead of an archive.
- Port-only additions mirror `mxmlc`: `-jobs`, `--check`, `--watch`,
  and structured `--diagnostics-format` / `--diagnostics-output`.
- Exit code 0 on success, 1 on configuration/compile errors.
