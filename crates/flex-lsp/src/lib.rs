//! `flex-lsp`: a stdio Language Server for ActionScript 3 and
//! MXML (lifecycle, document sync, diagnostics, hover,
//! definition, references, document and workspace symbols,
//! member/identifier/MXML-script completion, signature help,
//! rename, formatting — whole-document and range — plus
//! SWC-backed symbols and on-disk project context).
//!
//! Library crate (FLEX-303): the `flex-lsp` binary is a thin main
//! in `bin/flex-lsp` (`flex-lsp-cli` package) wiring real stdio
//! into [`server::run`].
//!
//! The binary speaks the LSP base protocol over stdio
//! ([`framing`]). ActionScript diagnostics come from the
//! `asc-frontend` parser plus its sibling-source semantic check;
//! MXML diagnostics from the `flex-mxml` parser. All source
//! diagnostics are normalized through `flex-compiler-core`'s
//! structured-diagnostics records before they become
//! `textDocument/publishDiagnostics` notifications. Hover,
//! definition, and references resolve through the `asc-frontend`
//! resolver ([`nav`]); requests with no honest answer
//! (unresolvable positions, unsupported features) answer
//! spec-shaped `null`, never fabricated data. See
//! `docs/workflow/lsp.md` for the protocol surface and
//! `docs/workflow/lsp-server.md` for the inventory, gap plan,
//! and the incremental-caching interface expectation.

pub mod documents;
pub mod framing;
pub mod nav;
pub mod positions;
pub mod project;
pub mod project_check;
pub mod server;
pub mod swc;

mod as2_diag;
mod diagnostics;
mod formatting;

pub use server::run;
