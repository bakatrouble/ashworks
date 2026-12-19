# Differences from the Java tools

The port matches the Java Apache Flex SDK 4.16.1 tools'
*behaviour* — command-line surface, diagnostics, exit codes, and
SWF/SWC files that other tools accept — not their bytes.

## Semantic equivalence, not byte identity

The same source compiled twice (debug and release builds of this
port) produced SWFs of 550 and 560 bytes differing in volatile
stamps such as ProductInfo dates and Metadata payload (verified
with `swf-inspect dump`). Java-vs-port outputs likewise differ in
such non-behavioural bytes. Use
[`swf-inspect diff`](tools/swf-inspect.md) — which canonicalizes
exactly those fields — when comparing outputs, rather than `cmp`.

## Help surfaces differ per tool

- clap tools (`flex`, `ffdec`, `asformat`, `aslint`,
  `abc-transplant`): `--help` prints generated help.
- Java-interface tools (`mxmlc`, `amxmlc`, `asdoc`, `digest`,
  `swcdepends`): `-help [syntax|list|advanced|aliases|details …]`
  and `-version`; `--help` prints the keyword summary.
- `compc`/`acompc`: `-help`/`--help` print only the banner in this
  build (verified); use `flex library --help` for the option list.
- `abc-verify`, `flex-lsp`, `copylocale`, `fdb`: no help flag at
  all — see their pages for what the flags actually do.

## Port-only additions

These exist only in this port (no Java counterpart):
`flex` subcommands and `flex.toml` projects with shell
completions; `-jobs` parallel compilation; `--check` / `--watch`;
`--incremental-cache-dir`; a default-on on-disk SWC catalog
cache (`FLEX_CATALOG_CACHE=off` disables; see
`configuration.md`); structured `--diagnostics-format`
(json/sarif); `ffdec` as a standalone decompiler CLI; and the
`asformat`/`aslint` flag spellings, which follow the Apache Royale
formatter/linter rather than any Flex SDK 4.16.1 tool (the Flex
SDK tree ships no formatter/linter).

## Gaps and gates

- AIR: configuration-preset behaviour (`amxmlc`/`acompc`) is
  implemented, but compiling real AIR-framework code needs an Adobe
  AIR SDK (`airglobal.swc`) that the Flex binary SDK does not
  contain; packaging (`adt`) and AIR runtime execution are outside
  the compilers entirely.
- `ffdec -renameInvalidIdentifiers` (Java's SWF-mutating
  command): use `--rename-identifiers` on `decompile` /
  `export-as3` instead (output-only renaming; the input SWF
  is never rewritten).
- `asc` standalone SWF emission needs an AVM builtins import; for
  applications, `mxmlc`/`flex build` are the supported path.

Anything else that is planned rather than verified is marked
explicitly on the relevant tool page.
