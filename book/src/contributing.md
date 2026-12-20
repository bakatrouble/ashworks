# Contributing

This book is the *user* documentation. Contributor documentation
lives in the repository itself:

- `AGENTS.md` (repository root) — working rules, parity policy,
  test/gate discipline. Read it first; it is authoritative over
  anything summarized elsewhere.
- `docs/workflow/current-state.md` — crate map and current status.
- `docs/workflow/` — per-subsystem design and measurement notes
  (for example `toml-project.md`, `formatter-linter.md`,
  `decompiler-corpus-gaps.md`, `lsp.md`, `fdb.md`).
- `docs/plan-mxmlc-rs.md` — the original port plan.

Build the tools with `cargo build` (see
[Install and build](install.md)), run the scoped test suites with
`cargo nextest run -p <crate>`, and rebuild this book with
`scripts/book.sh` after editing `book/src/`. With
[mise](https://mise.jdx.dev/) (`mise install` once), the same
workflows are tasks in the repo-root `mise.toml`: `mise run build`,
`mise run test`, `mise run check` (fmt:check + layout + lint),
`mise run book`, and `mise run hooks:install` for the prek hooks —
the plain cargo commands still work without mise. Keep book pages under
400 lines; examples in the book must be executed once and their
output checked before they are documented — mark anything else
Planned/unverified explicitly, as the tool pages do.
