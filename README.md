# ashworks

> Once there was a flash. Now all that's left is ash.

ashworks is a Rust toolchain for Adobe Flash and Apache Flex projects.
It compiles ActionScript 3 and MXML to SWF and SWC, takes SWF files
back apart into readable sources, and ships the editor and debugging
tools around them, as a set of native command-line programs with no
JVM.

It started as a port of the Apache Flex SDK 4.16.1 compiler and tools
and still speaks the same command-line language, so existing build
scripts keep working.

Documentation is published at
[bakatrouble.github.io/ashworks](https://bakatrouble.github.io/ashworks/).
Source and issues live at
[github.com/bakatrouble/ashworks](https://github.com/bakatrouble/ashworks)
([issues](https://github.com/bakatrouble/ashworks/issues)).

## What you get

- **Compilers.** `mxmlc` and `compc` for applications and libraries,
  plus the AIR variants `amxmlc` and `acompc`. Also `asc`, `asdoc`,
  `copylocale` and `fdb`, and — as `ashworks` subcommands — `fmt`,
  `lint`, `digest`, `font` and `deps` (the former standalone
  `asformat`, `aslint`, `digest`, `fontswf` and `swcdepends`
  binaries; legacy spellings keep working under the subcommands).
- **A modern CLI.** `ashworks` wraps the classic pipelines with
  `ashworks.toml` projects, shell completions and rustc-style diagnostics
  (source line, underlined span, notes), with `--json` and
  `--diagnostics-format` for tooling. Every legacy tool is also
  reachable as an `ashworks` subcommand.
- **A decompiler.** `ash-decompiler` turns a SWF into a loose XFL project or
  plain AS3 sources. It is a port of the JPEXS FFDec library.
- **An ActionScript 2 compiler.** The `ash-as2` crate compiles AS2
  to AVM1 SWFs. It is derived from the Rascal compiler.
- **Editor and debugger support.** `ashworks-lsp` is a language server
  for AS3 and MXML. `ashworks debug --ws` exposes the debugger over a
  local WebSocket.
- **Inspection utilities.** `ashworks inspect` and `ashworks verify`
  (subcommands), plus the `ash-transplant` binary.

## Compatibility

The reference behaviour is Apache Flex SDK **4.16.1**. The aim is the
same command-line options, diagnostics, exit codes and SWF/SWC output
that other tools can consume. It is **not** byte-identical output:
semantic equivalence is the bar, so volatile stamps and other
non-behavioural byte differences can occur. See
[Differences from the Java tools](book/src/differences-from-java.md).

Compiling real applications needs a Flex framework directory
(`frameworks/` from an Apache Flex SDK 4.16.1 installation), passed
with `--flexlib` or found through `FLEX_HOME`. The SDK itself is not
included.

## Install

Install any package straight from the
[git repository](https://github.com/bakatrouble/ashworks) — Rust 1.100
or newer and a C compiler are required (a few dependencies build
bundled C libraries, such as zlib):

```sh
cargo install --git https://github.com/bakatrouble/ashworks ashworks
cargo install --git https://github.com/bakatrouble/ashworks ashworks-compat
cargo install --git https://github.com/bakatrouble/ashworks ash-decompiler
cargo install --git https://github.com/bakatrouble/ashworks ash-transplant
cargo install --git https://github.com/bakatrouble/ashworks ashworks-lsp
```

Each command installs one binary into `~/.cargo/bin` under the
package's own name: `ashworks` (with its `inspect`, `verify`, `fmt`,
`lint`, `digest`, `font` and `deps` subcommands), `ashworks-compat`,
`ash-decompiler`, `ash-transplant` or `ashworks-lsp`. After
installing `ashworks-compat`, create the classic tool names next
to it:

```sh
ashworks-compat install-links
```

That makes `mxmlc`, `compc`, `amxmlc`, `acompc`, `asc`, `asdoc`,
`copylocale` and `fdb` available as links to the multicall binary
(or invoke a tool explicitly as `ashworks-compat mxmlc ...`). To
update an installed package, repeat its `cargo install` command
with `--force`; remove one with `cargo uninstall <package>`.
Installing does not include a Flex framework directory (see
Compatibility above). See
[Install and build](https://bakatrouble.github.io/ashworks/install.html)
for details (source: [`book/src/install.md`](book/src/install.md)).

## Build

You need Rust 1.100 or newer. With [mise](https://mise.jdx.dev/) the
pinned toolchain (Rust with rustfmt/clippy, cargo-nextest, mdBook,
Python, uv, prek) and the tasks below come from `mise.toml`:

```sh
mise install          # provision the pinned tools
mise run build:release
mise run check        # fmt:check + layout + lint
mise run test         # cargo nextest run --workspace --no-fail-fast
```

Without mise, the plain cargo command builds the same package set:

```sh
cargo build --release -p ashworks-compat -p ashworks -p ash-decompiler \
            -p ash-transplant -p ashworks-lsp
```

The binaries land in `target/release/`. The classic compilers are
shipped as links to the one `ashworks-compat` multicall binary
(`mxmlc`, `compc`, `amxmlc`, `acompc`, `asc`, `asdoc`, `copylocale`,
`fdb`); run `ashworks-compat install-links` next to the binary to
create the links, or invoke a tool explicitly as
`ashworks-compat mxmlc ...`. See [Install and build](book/src/install.md).

## Quick start

```sh
export FLEX_HOME=/path/to/apache-flex-sdk-4.16.1-bin

cat > Hello.as <<'EOF'
package {
    import flash.display.Sprite;
    public class Hello extends Sprite {
        public function Hello() { trace("hello"); }
    }
}
EOF

ashworks-compat mxmlc --flexlib "$FLEX_HOME/frameworks" -output Hello.swf Hello.as
```

Or with the modern CLI:

```sh
ashworks build --flexlib "$FLEX_HOME/frameworks" -o Hello.swf Hello.as
```

The [Quickstart](book/src/quickstart.md) also covers an MXML
application and a library.

## Documentation

User documentation is published at
[bakatrouble.github.io/ashworks](https://bakatrouble.github.io/ashworks/);
its sources are an mdBook in [`book/`](book/). Start with the
[introduction](book/src/introduction.md), or build it:

```sh
scripts/book.sh          # builds to book/book/ (git-ignored)
scripts/book.sh serve    # local mdBook dev server
# or, with mise: `mise run book` / `mise run book:serve`
```

Contributor notes live in the repository alongside the sources.

## Attributions

ashworks stands on other people's work. It is not affiliated with or
endorsed by any of the projects below.

### Apache Flex SDK

The compilers and tools are a port of the Apache Flex SDK 4.16.1 and
reproduce its behavior, message catalogs and generated-code shapes.
The localized message catalogs under `crates/localization/catalog`
are copied from the SDK sources.

- Apache Flex, Copyright 2012-2017 The Apache Software Foundation
  (Apache License 2.0).
- The original code, known as Adobe Flex, is Copyright 2003-2012
  Adobe Systems Incorporated.
- The `asc` compiler contains code written by Jeff Dyer, Copyright
  Mountain View Compiler Company (1998-2003).

### FFDec (JPEXS Free Flash Decompiler)

The decompiler stack (`ffdec-lib`, the `ash-decompiler` CLI and
`ash-transplant`) is a port of the `ffdec_lib` library from the JPEXS
Free Flash Decompiler (FFDec). Because of that, these crates are
licensed LGPL-3.0-or-later, not Apache-2.0. Many files cite the Java
source they port.

### Rascal

The `flex-as2` crate (ActionScript 2 parser, resolver, intermediate
representation, AVM1 code generation and SWF emission) is derived
from Rascal 0.3.6 by Nathan Adams (github.com/Dinnerbone/rascal),
Copyright (c) 2025 Nathan Adams, used under the Apache License 2.0.
The lexer and parser are rewritten on `logos` and `chumsky`; the rest
follows Rascal closely. Per-file headers mark the derived files as
modified, and some test fixtures come from other upstream projects
(see `crates/as2/tests/fixtures/README.md`).

Full notices are in `NOTICE`.

## License

Apache-2.0, except the decompiler stack (`ffdec-lib`, the `ash-decompiler`
CLI and `ash-transplant`), which is LGPL-3.0-or-later because it
ports JPEXS FFDec code. The `ash-as2` crate carries Apache-2.0
headers and a notice for the Rascal code it derives from. See
`LICENSE` and `NOTICE`.
