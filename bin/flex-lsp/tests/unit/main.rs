//! Unit tests for `flex-lsp` (public API only).
//!
//! Protocol tests drive the server through in-memory
//! read/write pairs: framed JSON-RPC in, framed JSON-RPC out.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod completion;
mod diagnostics_sync;
mod document_symbol;
mod formatting;
mod framing;
mod harness;
mod hover_definition;
mod identifier_completion;
mod lifecycle;
mod mxml_script;
mod position_encodings;
mod positions;
mod project_context;
mod project_watched;
mod references;
mod rename;
mod signature_help;
mod swc_symbols;
mod workspace_symbol;
