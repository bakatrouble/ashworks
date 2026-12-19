//! `asc-semantics`: semantic passes over the `asc-parser` AST
//! (split from `asc-frontend` in FLEX-287).
//!
//! [`semantics::Resolver`] — scopes, import resolution,
//! class/interface/namespace symbol tables — mirroring `FlowAnalyzer`
//! fa_part1 + `resolveInheritance`; [`typed`] and [`type_lattice`]
//! hold the typing facts it produces. Full flow typing, constant
//! folding, and codegen (`ConstantEvaluator`, `CodeGenerator`, …)
//! are not yet. See `docs/workflow/spike-asc.md` for the planned
//! pass order.
pub mod semantics;
pub mod type_lattice;
pub mod typed;
