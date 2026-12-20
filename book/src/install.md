# Install and build

The tools can be installed with `cargo install` straight from the
[git repository](https://github.com/bakatrouble/ashworks), or built
from a checkout of it (next section).

## Install with `cargo install`

You need Rust **1.100** or newer (the workspace `rust-version`) and
a C compiler: a few dependencies build bundled C libraries (for
example zlib). Each binary is its own package, installed into
`~/.cargo/bin` under the package's own name; install only the
packages you need:

```sh
cargo install --git https://github.com/bakatrouble/ashworks ashworks
cargo install --git https://github.com/bakatrouble/ashworks ashworks-compat
cargo install --git https://github.com/bakatrouble/ashworks ash-decompiler
cargo install --git https://github.com/bakatrouble/ashworks ash-transplant
cargo install --git https://github.com/bakatrouble/ashworks ashworks-lsp
```

| Package | Installed binary | Notes |
|---|---|---|
| `ashworks` | `ashworks` | Modern CLI, incl. `inspect`/`verify`/`fmt`/`lint`/`digest`/`font`/`deps` subcommands |
| `ashworks-compat` | `ashworks-compat` | Multicall binary for `mxmlc`, `compc`, `amxmlc`, `acompc`, `asc`, `asdoc`, `copylocale`, `fdb` (links below) |
| `ash-decompiler` | `ash-decompiler` | LGPL-3.0-or-later (see the licence note below) |
| `ash-transplant` | `ash-transplant` | LGPL-3.0-or-later |
| `ashworks-lsp` | `ashworks-lsp` | Stdio language server for editors |

The eight legacy tools are links to the one `ashworks-compat`
multicall binary. After installing it, create the classic names
next to the binary (`~/.cargo/bin` by default) with:

```sh
ashworks-compat install-links
```

`--dir <dir>` places the links elsewhere, `--copy` makes copies
instead of symlinks. Invoking a link (or the explicit
`ashworks-compat mxmlc ...` form) runs that tool.

To update an installed package, repeat its `cargo install` command
with `--force`; to remove one, use `cargo uninstall <package>`:

```sh
cargo install --git https://github.com/bakatrouble/ashworks ashworks --force
cargo uninstall ashworks
```

Installing does not include a Flex framework directory: the
compilers still need a flexlib via `--flexlib` or `FLEX_HOME` (see
"Point the compilers at a Flex framework" below). Tagged releases
also carry prebuilt archives with all five binaries and the
classic-name links ready-made, attached by the release workflow.

## Build the tools from source

The workspace requires Rust **1.100**
(`rust-version = "1.100"` in the workspace `Cargo.toml`). From a
checkout of this repository, build every shipped binary with:

```sh
cargo build -p ashworks-compat -p ashworks -p ash-decompiler \
            -p ash-transplant -p ashworks-lsp
```

With [mise](https://mise.jdx.dev/) installed, `mise install`
provisions the pinned toolchain (Rust 1.100 with rustfmt/clippy,
cargo-nextest, mdBook, Python, uv, prek) from the repo-root
`mise.toml`, and `mise run build` (or `mise run build:release`)
builds the same package set. The plain cargo commands keep working
without mise.

That command succeeds on the tree this book was written against and
produces, under `target/debug/`:

| Binary (user name) | Cargo binary name |
|---|---|
| `mxmlc`, `compc`, `amxmlc`, `acompc`, `asc`, `asdoc`, `copylocale`, `fdb` | `ashworks-compat` (multicall; see below) |
| `ashworks` (incl. `inspect`/`verify`/`fmt`/`lint`/`digest`/`font`/`deps` subcommands) | `ashworks` |
| `ash-decompiler` | `ash-decompiler` |
| `ash-transplant`, `ashworks-lsp` | same name |

Add `--release` for optimized binaries. The debug and release
binaries behave the same; only speed and size differ.

The eight legacy tools are links to the one `ashworks-compat`
multicall binary: invoking the binary through a link named
`mxmlc` (or `ashworks-compat mxmlc ...` explicitly) runs that
tool. After a cargo build, create the links next to the binary
with `target/release/ashworks-compat install-links` (add
`--dir <dir>` to place them elsewhere, `--copy` for copies
instead of symlinks); release archives already contain the
links, named by their classic names.

Licence note: the workspace is Apache-2.0, except the decompiler
stack (`ffdec-lib`, the `ash-decompiler` CLI, and `ash-transplant`), which is
LGPL-3.0-or-later because it ports JPEXS FFDec code. See the
`LICENSE` files in those crates.

## Point the compilers at a Flex framework

The compilers need a **flexlib**: the `frameworks/` directory of a
Flex SDK 4.16.1 installation (it holds `flex-config.xml`, the
framework SWCs under `libs/`, and the player global under
`libs/player/`).

Resolution order for `--flexlib` (as printed by `ashworks build --help`):

1. An explicit `--flexlib <path>` flag (the classic tools also accept
   the Java spelling `-flexlib=<path>` and the launcher token
   `+flexlib=<path>`).
2. `$FLEX_HOME/frameworks` when `FLEX_HOME` is set — note the
   `frameworks` segment is appended to `FLEX_HOME`.
3. `application.home/frameworks` from the launcher environment.
4. `"."` (the current directory) as the last resort.

`--configname <name>` (default `flex`) selects
`${flexlib}/<name>-config.xml`; the AIR tools use the `air` preset
(see [amxmlc](tools/amxmlc.md)).

Example — set `FLEX_HOME` to the root of a Flex SDK 4.16.1 install:

```sh
export FLEX_HOME=/path/to/apache-flex-sdk-4.16.1-bin
ashworks-compat mxmlc --flexlib "$FLEX_HOME/frameworks" -output Hello.swf Hello.as
```

## Build this book

The book sources live in `book/` (`book.toml`, `src/SUMMARY.md`,
`src/**`) and are published at
[bakatrouble.github.io/ashworks](https://bakatrouble.github.io/ashworks/).
With [mdBook](https://github.com/rust-lang/mdBook)
installed (this book was built with mdBook 0.5.4):

```sh
scripts/book.sh          # mdbook build book && mdbook test book
```

or, with mise (which pins mdBook 0.5.4 in `mise.toml`):
`mise run book`, `mise run book:serve`, `mise run book:test`.

`scripts/book.sh serve` runs the mdBook dev server and
`scripts/book.sh clean` removes the output. Build output goes to
`book/book/` and is git-ignored; the sources in `book/src/` are the
committed part.
