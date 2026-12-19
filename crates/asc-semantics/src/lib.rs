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
pub mod semantics;
pub mod type_lattice;
pub mod typed;
