# Introduction

This book is the user documentation for the tools shipped from this
repository: a Rust port of the Apache Flex SDK 4.16.1 compiler and
related utilities.

The port targets the same command-line surface and the same
user-visible behaviour as the Java tools (diagnostics, exit codes,
SWF/SWC output that other tools can consume). It does **not** promise
byte-identical output files: semantic equivalence is the bar, so
volatile stamps and other non-behavioural byte differences may occur.
See [Differences from the Java tools](differences-from-java.md).

## What is in the box

- Application and library compilers: `mxmlc`, `compc`, and their AIR
  variants `amxmlc` / `acompc`.
- Companion compiler tools: `asc`, `asdoc`, `digest`, `swcdepends`,
  `copylocale`, `fontswf`, `fdb`, `asformat`, `aslint`.
- A modern `flex` command that wraps the classic pipelines and adds
  `flex.toml` projects and shell completions.
- `ffdec`, a SWF decompiler that emits a loose XFL project or plain
  AS3 sources.
- Inspection utilities: `swf-inspect` / `swc-inspect`, `abc-verify`,
  `abc-transplant`.
- `flex-lsp`, a stdio language server for editors.

Each binary has its own page under
[Tool reference](tools/mxmlc.md). The
[Quickstart](quickstart.md) chapter compiles a hello-world program,
an MXML application, and a library end to end.

## Status and compatibility

- The reference behaviour is Apache Flex SDK **4.16.1**
  (`Version 4.16.1 build 20171115` in the classic tools' banners).
- Compiling real applications needs a Flex framework directory
  ("flexlib"): the `frameworks/` tree of an Apache Flex SDK 4.16.1
  installation, passed with `--flexlib` / `-flexlib` or found via
  `FLEX_HOME` (see [Install and build](install.md)).
- Features that are planned but not present in a binary are marked
  **Planned / unverified** on that tool's page. For example,
  `ffdec decompile --deobfuscate` is not accepted by the current
  `ffdec` binary (verified: it exits 2 with
  `error: unexpected argument '--deobfuscate' found`).

## Conventions in this book

- Commands are shown in their user spelling (`mxmlc`, `compc`, …).
  The Cargo binary names for the classic compilers carry a `-cli`
  suffix (`mxmlc-cli`, `compc-cli`, `acompc-cli`, `amxmlc-cli`);
  the other binaries keep their plain names. Rename or symlink the
  `-cli` binaries to the classic names if your scripts expect them.
- Every example command in this book was executed once against the
  binaries built from this source tree, and its output checked.
  Byte counts and absolute paths in sample output are from the
  machine where it was run; yours will differ in those details.
- Internal contributor documentation lives in `docs/workflow/` in
  the repository, not in this book. See
  [Contributing](contributing.md).
