# Introduction

> Once there was a flash. Now all that's left is ash.

This book is the user documentation for **ashworks**, a Rust
toolchain for Adobe Flash and Apache Flex projects. It started as a
port of the Apache Flex SDK 4.16.1 compiler and related utilities,
and the tools shipped from this repository keep that command-line
surface.

This book is published at
[bakatrouble.github.io/ashworks](https://bakatrouble.github.io/ashworks/);
its sources live in the
[ashworks repository](https://github.com/bakatrouble/ashworks)
alongside the tools, where issues can be reported
([issues](https://github.com/bakatrouble/ashworks/issues)).

The port targets the same command-line surface and the same
user-visible behaviour as the Java tools (diagnostics, exit codes,
SWF/SWC output that other tools can consume). It does **not** promise
byte-identical output files: semantic equivalence is the bar, so
volatile stamps and other non-behavioural byte differences may occur.
See [Differences from the Java tools](differences-from-java.md).

## What is in the box

- Application and library compilers: `mxmlc`, `compc`, and their AIR
  variants `amxmlc` / `acompc`.
- Companion compiler tools: `asc`, `asdoc`, `copylocale`, `fdb`, and
  the `ashworks` subcommands `fmt`, `lint`, `digest`, `font` and
  `deps` (the former `asformat`, `aslint`, `digest`, `fontswf` and
  `swcdepends` binaries).
- A modern `ashworks` command that wraps the classic pipelines and adds
  `ashworks.toml` projects and shell completions.
- `ash-decompiler`, a SWF decompiler that emits a loose XFL project or plain
  AS3 sources.
- Inspection utilities: `ashworks inspect` and `ashworks verify`
  subcommands, plus `ash-transplant`.
- `ashworks-lsp`, a stdio language server for editors.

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
  **Planned / unverified** on that tool's page.

## Conventions in this book

- Commands are shown in their user spelling (`mxmlc`, `compc`, …).
  The eight legacy SDK tools ship as one multicall Cargo binary,
  `ashworks-compat`, reached through links named after each classic
  tool (`mxmlc`, `compc`, `amxmlc`, `acompc`, `asc`, `asdoc`,
  `copylocale`, `fdb`) or the explicit form
  (`ashworks-compat mxmlc ...`). Create the links with
  `ashworks-compat install-links`; release archives contain them
  ready-made. The modern tools keep their plain names.
- Every example command in this book was executed once against the
  binaries built from this source tree, and its output checked.
  Byte counts and absolute paths in sample output are from the
  machine where it was run; yours will differ in those details.
- See [Contributing](contributing.md) for build and test
  instructions.
