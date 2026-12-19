//! `asc-semantics`: semantic passes over the `asc-parser` AST
//! (split from `asc-frontend` in FLEX-287).
//!
//! [`semantics::Resolver`] — scopes, import resolution,
//! class/interface/namespace symbol tables, flow typing, and the
//! diagnostic checks — mirroring `FlowAnalyzer` (fa_part1 +
//! `resolveInheritance`) and the strict-coupling slice of
//! `ConstantEvaluator`. [`typed`] publishes the resulting facts
//! (per-call receiver types and QNames, declared and flow-narrowed
//! variable types, cross-unit catalog lookups) as the additive
//! `Lowering` API the `flex-as3` passes consume, and
//! [`type_lattice`] holds the nominal assignability lattice those
//! checks share. Constant folding and bytecode emission are not
//! here: folding facts are consumed during resolution, and code
//! generation lives in `abc-emit`.
//!
//! Source loading goes through the shared [`SourceProvider`]
//! seam (`flex-source`, FLEX-332): embedders and tests stage
//! sources in memory or on disk and feed them with
//! [`semantics::Resolver::add_source_from_provider`]; the
//! string/`Program` form ([`semantics::Resolver::add_source`])
//! is unchanged.
pub mod semantics;
pub mod type_lattice;
pub mod typed;

pub use flex_source::{FileSystemSourceProvider, InMemorySourceProvider, SourceProvider};
