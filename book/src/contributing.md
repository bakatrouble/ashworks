# Contributing

This book is the *user* documentation. Contributor notes live
in the repository alongside the sources.

Build the tools with `cargo build` (see
[Install and build](install.md)), run the scoped test suites with
`cargo nextest run -p <crate>` (scoped nextest runs of
`ash-compiler`, `golden-harness`, and `ash-transplant` build the
`ashworks-compat` binary automatically via the nextest setup
script in `.config/nextest.toml`; plain `cargo test` runs of
`ash-compiler` need `cargo build -p ashworks-compat` first),
and rebuild this book with
`scripts/book.sh` after editing `book/src/`. With
[mise](https://mise.jdx.dev/) (`mise install` once), the same
workflows are tasks in the repo-root `mise.toml`: `mise run build`,
`mise run test`, `mise run check` (fmt:check + layout + lint),
`mise run book`, and `mise run hooks:install` for the prek hooks —
the plain cargo commands still work without mise. Keep book pages under
400 lines; examples in the book must be executed once and their
output checked before they are documented — mark anything else
Planned/unverified explicitly, as the tool pages do.
