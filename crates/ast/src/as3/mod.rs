//! The AS3 AST: node types ([`ast`]), source spans ([`span`]),
//! immutable/mutable visitors plus the post-parse numbering pass
//! ([`visit`]), and the `NodeId`-keyed trivia side-table types
//! ([`trivia`], built by `ash-asc-parser` from recorded lexer gaps).

pub mod ast;
pub mod span;
pub mod trivia;
pub mod visit;

pub use span::Span;
pub use trivia::{CommentKind, NodeTrivia, TriviaComment, TriviaTable};
pub use visit::number_nodes;
