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

pub mod abc_emit;
pub mod adapter_support;
pub mod api;
pub mod cache_hash;
pub mod config;
pub mod implements;
pub mod mime;
pub mod pool;
pub mod prepared;
pub mod records;
pub mod resolve;
pub mod resolve_state;
pub mod source;
mod source_decode;
pub mod symbol_table;
pub mod unit;
pub mod workflow;

pub use api::{
    CompilerSlot, NoPreLink, PreCompileExtension, PreCompileInputs, PreLink, Stage, SubCompiler,
};
pub use config::{CompileConfig, CompileError, SubCompilerFailureKind};
pub use resolve::{ClasspathOverlap, NamespaceManifests, SwcLibpath};
pub use resolve_state::{MultiName, UnitResolveState};
pub use source::{
    GeneratedKind, Source, SourceList, SourcePath, SourceResolver, decode_source_text,
};
pub use symbol_table::{SymbolIndex, SymbolTable};
pub use unit::{
    Assets, CompilationUnit, CompilerContext, DefKind, Definition, Defs, Dependency, Deps,
    Diagnostic, Diags, GeneratedArtifact, LicensedClassReq, UnitAsset, UnitEmbed, UnitEmbedClass,
    UnitImage,
};
pub use workflow::Workflow;

/// Sanitize one path segment into a valid AS3 identifier fragment
/// (non-alphanumeric runs collapse to a single `_`; a leading digit
/// is escaped with a preceding `_`).
#[must_use]
pub fn sanitize_ident(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for (index, char) in part.chars().enumerate() {
        if char.is_ascii_alphanumeric() || char == '_' {
            if index == 0 && char.is_ascii_digit() {
                out.push('_');
            }
            out.push(char);
        } else if out.is_empty() || !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}
