# Differences from the Java tools

The port matches the Java Apache Flex SDK 4.16.1 tools'
*behaviour* — command-line surface, diagnostics, exit codes, and
SWF/SWC files that other tools accept — not their bytes.

## Semantic equivalence, not byte identity

The same source compiled twice (debug and release builds of this
port) produced SWFs of 550 and 560 bytes differing in volatile
stamps such as ProductInfo dates and Metadata payload (verified
with `ashworks inspect dump`). Java-vs-port outputs likewise differ in
such non-behavioural bytes. Use
[`ashworks inspect diff`](tools/ashworks.md) — which canonicalizes
exactly those fields — when comparing outputs, rather than `cmp`.

## Help surfaces differ per tool

- clap tools (`ashworks`, `ash-decompiler`, `ash-transplant`):
  `--help` prints generated help.
- Java-interface tools (`mxmlc`, `amxmlc`, `asdoc`):
  `-help [syntax|list|advanced|aliases|details …]` and `-version`;
  `--help` prints the keyword summary. The former standalone
  `digest` / `swcdepends` / `fontswf` binaries now live under
  `ashworks` (`digest` / `deps` / `font` subcommands): their
  single-dash `-help`/`-version` forms forward verbatim to the
  tool libraries, while `--help` prints the clap help.
- `compc`/`acompc`: `-help`/`--help` print only the banner in this
  build (verified); use `ashworks library --help` for the option list.
- `ashworks-lsp`, `copylocale`, `fdb`: no help flag at
  all — see their pages for what the flags actually do.
  (`ashworks verify` has a real `--help`.)

## Port-only additions

These exist only in this port (no Java counterpart):
`ashworks` subcommands and `ashworks.toml` projects with shell
completions; `-jobs` parallel compilation; `--check` / `--watch`;
`--incremental-cache-dir`; a default-on on-disk SWC catalog
cache (`FLEX_CATALOG_CACHE=off` disables; see
`configuration.md`); structured `--diagnostics-format`
(json/sarif); `ash-decompiler` as a standalone decompiler CLI; and the
the `ashworks fmt`/`ashworks lint` flag spellings (the former
`asformat`/`aslint` binaries), which follow the Apache Royale
formatter/linter rather than any Flex SDK 4.16.1 tool (the Flex
SDK tree ships no formatter/linter).

## Gaps and gates

- AIR: configuration-preset behaviour (`amxmlc`/`acompc`) is
  implemented, but compiling real AIR-framework code needs an Adobe
  AIR SDK (`airglobal.swc`) that the Flex binary SDK does not
  contain; packaging (`adt`) and AIR runtime execution are outside
  the compilers entirely.
- `ash-decompiler -renameInvalidIdentifiers` (Java's SWF-mutating
  command): use `--rename-identifiers` on `decompile` /
  `export-as3` instead (output-only renaming; the input SWF
  is never rewritten).
- `asc` standalone SWF emission needs an AVM builtins import; for
  applications, `mxmlc`/`ashworks build` are the supported path.

Anything else that is planned rather than verified is marked
explicitly on the relevant tool page.
