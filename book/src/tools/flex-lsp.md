# flex-lsp — language server

Cargo binary: `flex-lsp`. A stdio Language Server Protocol (LSP)
server for ActionScript 3 and MXML. It has no `--help`/`--version`
surface: it speaks framed JSON-RPC on stdin/stdout, nothing logs to
stdout, and with stdin empty/`--help` it exits 1 (no `shutdown` was
received). Point your editor at the binary as the server command.

## Verified lifecycle

Sending `initialize` → `shutdown` → `exit` frames (Content-Length
delimited JSON-RPC 2.0) was executed against the built binary:
exit 0, with an `initialize` result whose capabilities include
(in the server's own JSON):

- `textDocumentSync: {openClose: true, change: 2}` (incremental)
- `hoverProvider`, `definitionProvider`, `referencesProvider`,
  `documentSymbolProvider`: true
- `workspaceSymbolProvider: {resolveProvider: false}`
- `completionProvider: {triggerCharacters: ["."], resolveProvider: false}`
- `signatureHelpProvider: {triggerCharacters: ["(", ","], retriggerCharacters: [","]}`
- `renameProvider: {prepareProvider: true}`
- `documentFormattingProvider`, `documentRangeFormattingProvider`: true
- `positionEncoding` negotiated at `initialize` (UTF-16 by default)
- `serverInfo: {name: "flex-lsp", version: "0.1.0"}`

`shutdown` answers `null` and arms exit 0; `exit`/EOF ends the loop
(0 after `shutdown`, else 1). Requests before `initialize` are
answered with `-32002` (server not initialized) — see
`docs/workflow/lsp.md` in the repository for the full protocol
table.

## Features (documented surface)

- Diagnostics on open/change for `.as` documents (parse + semantic)
  and `<fx:Script>` fragments in `.mxml`; hover, definition,
  references, document/workspace symbols; member and bare-name
  completion; signature help; rename; whole-document and range
  formatting via the shared `asformat` formatter.
- `initializationOptions` may carry `swcPaths` (SWC-backed
  completion/hover) and `sourcePaths` (on-disk project context),
  per `docs/workflow/lsp.md`.

**Planned / unverified in this book's pass:** beyond the
`initialize`/`shutdown`/`exit` round-trip above, request-level
behaviour (hover/completion/etc. over a live editor session) was
not exercised for this book; rely on `docs/workflow/lsp.md` and the
crate's tests (`cargo nextest run -p flex-lsp`) for that surface.
