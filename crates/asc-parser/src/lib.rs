//! `asc-parser`: `macromedia.asc.parser` (split from `asc-frontend`
//! in FLEX-287; semantic passes live in `asc-semantics`).
//!
//! - [`lexer`] mirrors `Scanner.java` + `Tokens.java` with Logos and
//!   context-sensitive literal scanners. It is the token source for
//!   the Chumsky grammar (and a public API for formatters/tools).
//! - [`ast`] mirrors the `*Node.java` family (one Rust type per node group).
//! - [`parser`] mirrors `Parser.parseProgram` / `parseDirectives` with
//!   the Chumsky combinator grammar as the sole parser (FLEX-237),
//!   including `define_*` directive parsing.
//! - [`visit`] walks the finished tree: `Visit`/`VisitMut` visitors
//!   over every node variant, plus `number_nodes`, the post-parse
//!   pass that assigns each node its per-file `NodeId` in source
//!   order.
pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod visit;

pub use ast::{NodeId, Symbol};
pub use diag::AscCode;
pub use visit::number_nodes;
