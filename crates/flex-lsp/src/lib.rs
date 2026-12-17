//! `flex-lsp`: a stdio Language Server for ActionScript 3 and
//! MXML (lifecycle, document sync, diagnostics, and — for
//! ActionScript — hover, definition, references, document and
//! workspace symbols, member completion, and formatting).
//!
//! The binary speaks the LSP base protocol over stdio
//! ([`framing`]). ActionScript diagnostics come from the
//! `asc-frontend` parser plus its sibling-source semantic check;
//! MXML diagnostics from the `flex-mxml` parser. All source
//! diagnostics are normalized through `flex-compiler-core`'s
//! structured-diagnostics records before they become
//! `textDocument/publishDiagnostics` notifications. Hover,
//! definition, and references resolve through the `asc-frontend`
//! resolver ([`nav`]); completion and the remaining feature
//! requests are not implemented yet — those requests answer
//! `null`. See
//! `docs/workflow/lsp.md` for the protocol surface, the
//! position-mapping rules, and the follow-up map.

pub mod documents;
pub mod framing;
pub mod nav;
pub mod positions;
pub mod project;
pub mod server;
pub mod swc;

mod diagnostics;
mod formatting;

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-lsp";

pub use server::run;
