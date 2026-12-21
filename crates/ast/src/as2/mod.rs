//! The AS2 AST: node types ([`ast`]), source spans ([`span`]),
//! post-parse numbering, and the lexer-gap trivia side table
//! ([`ast::trivia`]).

pub mod ast;
pub mod span;

pub use span::{FileId, Span, Spanned};
