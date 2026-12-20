//! `asc-parser`: `macromedia.asc.parser` (split from `asc-frontend`
//! in; semantic passes live in `asc-semantics`).
//!
//! - [`lexer`] mirrors `Scanner.java` + `Tokens.java` with Logos and
//!   context-sensitive literal scanners. It is the token source for
//!   the Chumsky grammar (and a public API for formatters/tools).
//! - [`ast`] mirrors the `*Node.java` family (one Rust type per node group).
//! - [`parser`] mirrors `Parser.parseProgram` / `parseDirectives` with
//!   the Chumsky combinator grammar as the sole parser,
//!   including `define_*` directive parsing.
//! - [`visit`] walks the finished tree: `Visit`/`VisitMut` visitors
//!   over every node variant, plus `number_nodes`, the post-parse
//!   pass that assigns each node its per-file `NodeId` in source
//!   order.
//! - [`trivia`] builds the `NodeId`-keyed comment/blank-line side
//!   table from recorded lexer gaps (opt-in; the compiler path
//!   records nothing).
pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod trivia;
pub mod visit;

pub use ash_ids::{NodeId, Symbol};
pub use diag::AscCode;
pub use trivia::{CommentKind, NodeTrivia, TriviaComment, TriviaTable};
pub use visit::number_nodes;
