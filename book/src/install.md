# Install and build

## Build the tools from source

The workspace requires Rust **1.100**
(`rust-version = "1.100"` in the workspace `Cargo.toml`). From a
checkout of this repository, build every shipped binary with:

```sh
cargo build -p ashworks-compat -p ashworks -p ash-decompiler \
            -p ash-verify -p ash-transplant -p ashworks-lsp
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
| `asformat`, `aslint`, `digest`, `fontswf`, `swcdepends` | same name |
| `ashworks` (incl. `inspect`/`verify` subcommands) | `ashworks` |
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
`src/**`). With [mdBook](https://github.com/rust-lang/mdBook)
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
