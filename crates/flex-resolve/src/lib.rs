//! `flex-resolve`: symbol-table seeding, name resolution state,
//! and dependency discovery for the Flex compiler (extracted
//! from `flex-compiler-core` in FLEX-289; see
//! `docs/workflow/arch-review-project.md` section 4a).
//!
//! Holds the [`resolve`] module tree (source-path / SWC seeding,
//! ABC class tables, component info, namespace manifests), the
//! per-unit unresolved-name state ([`resolve_state`]), the
//! [`symbol_table`], the stable [`cache_hash::Hash64`] hasher,
//! the slot MIME constants ([`mime`]), and the shared rayon
//! [`pool`] seam every parallel stage executes on.

pub mod api;
pub mod cache_hash;
pub mod mime;
pub mod pool;
pub mod resolve;
pub mod resolve_state;
pub mod source;
pub mod symbol_table;
pub mod unit;
pub mod workflow;

pub use api::{CompilerSlot, Stage};
pub use resolve::ClasspathOverlap;
pub use resolve_state::{MultiName, UnitResolveState};
pub use source::{GeneratedKind, Source, SourceList, SourcePath, SourceResolver};
pub use symbol_table::{SymbolIndex, SymbolTable};
pub use unit::{
    Assets, CompilationUnit, CompilerContext, DefKind, Definition, Defs, Dependency, Deps,
    Diagnostic, Diags, GeneratedArtifact, LicensedClassReq, UnitAsset, UnitEmbed, UnitEmbedClass,
    UnitImage,
};
pub use workflow::Workflow;
