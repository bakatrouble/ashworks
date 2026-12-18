//! `asc-frontend`: `macromedia.asc.parser` + `semantics` (spike).
//!
//! Ports the ASC frontend entry surface at small scale:
//! - [`lexer`] mirrors `Scanner.java` + `Tokens.java` with Logos and
//!   context-sensitive literal scanners. It is the token source for
//!   the Chumsky grammar (and a public API for formatters/tools).
//! - [`ast`] mirrors the `*Node.java` family (one Rust type per node group).
//! - [`parser`] mirrors `Parser.parseProgram` / `parseDirectives` with
//!   the Chumsky combinator grammar as the sole parser (FLEX-237).
//!
//! Semantic passes (`semantics::Resolver` — scopes, import resolution,
//! class/interface/namespace symbol tables — mirroring `FlowAnalyzer`
//! fa_part1 + `resolveInheritance`) are implemented; full flow typing,
//! constant folding, and codegen (`ConstantEvaluator`, `CodeGenerator`, …)
//! are not yet. See `docs/workflow/spike-asc.md` for the planned pass order.

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod semantics;
pub mod type_lattice;
pub mod typed;

pub use diag::AscCode;
