//! `asc-frontend`: `macromedia.asc.parser` + `semantics` (spike).
//!
//! Ports the ASC frontend entry surface at small scale:
//! - [`lexer`] mirrors `Scanner.java` + `Tokens.java` with Logos and
//!   context-sensitive literal scanners.
//! - [`ast`] mirrors the `*Node.java` family (one Rust type per node group).
//! - [`parser`] mirrors `Parser.parseProgram` / `parseDirectives` (recursive descent
//!   over the smallest compilable ActionScript subset).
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

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "asc-frontend";

pub use diag::AscCode;

/// Placeholder entry point for the future ASC frontend.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}
