//! Source provider re-exports: the shared seam (FLEX-332).
//!
//! The trait and the filesystem implementation were derived
//! from Rascal 0.3.6 (`crates/rascal/src/provider.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`) and lived here
//! (FLEX-324); they moved verbatim to the `flex-source` leaf
//! crate so the AS3 path (`asc-semantics`/`flex-lsp`) and this
//! AS2 frontend consume one definition. This module preserves
//! the `flex_as2::provider::…` paths and adds the in-memory
//! implementation for tempdir-free embedders.

pub use flex_source::{FileSystemSourceProvider, InMemorySourceProvider, SourceProvider};
