# ashworks-lsp — language server

Cargo binary: `ashworks-lsp`. A stdio Language Server Protocol (LSP)
server for ActionScript 3 and MXML. It has no `--help`/`--version`
surface: it speaks framed JSON-RPC on stdin/stdout, nothing logs to
stdout, and with stdin empty/`--help` it exits 1 (no `shutdown` was
received). Point your editor at the binary as the server command
(Zed's extension launches `ashworks-lsp` by this name); it reports
`serverInfo.name` as `ashworks-lsp`.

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
- `serverInfo: {name: "ashworks-lsp", version: "0.1.0"}`

`shutdown` answers `null` and arms exit 0; `exit`/EOF ends the loop
(0 after `shutdown`, else 1). Requests before `initialize` are
answered with `-32002` (server not initialized); the crate's
tests cover the full protocol surface.

## Features (documented surface)

- Diagnostics on open/change for `.as` documents (parse + semantic)
  and `<fx:Script>` fragments in `.mxml`; hover, definition,
  references, document/workspace symbols; member and bare-name
  completion; signature help; rename; whole-document and range
  formatting via the shared formatter (`ashworks fmt`).
- `initializationOptions` may carry `swcPaths` (SWC-backed
  completion/hover) and `sourcePaths` (on-disk project context).

**Planned / unverified in this book's pass:** beyond the
`initialize`/`shutdown`/`exit` round-trip above, request-level
behaviour (hover/completion/etc. over a live editor session) was
not exercised for this book; rely on the crate's tests
(`cargo nextest run -p ash-lsp`) for that surface.
