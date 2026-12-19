//! `flex-as2`: ActionScript 2 frontend — lexer, parser, resolver
//! (AST → HIR), AVM1 code generator and SWF emission.
//!
//! Derived from Rascal 0.3.6 (github.com/Dinnerbone/rascal, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`),
//! Copyright (c) 2025 Nathan Adams, licensed under the Apache
//! License, Version 2.0 (see the repository root `LICENSE` and
//! `NOTICE`, "Rascal" entry). Per-file derivation headers record
//! the upstream path and the local modifications; the lexer/parser
//! are a logos+chumsky translation (lead decision, FLEX-324 —
//! `docs/workflow/as2-rascal-design.md` §12), the AST/HIR/resolver/
//! codegen are near-1:1 ports where unchanged.
//!
//! Slices land incrementally (FLEX-324): lexer + tokens + AST first,
//! then the chumsky parser with Rascal-oracle parity fixtures, the
//! resolver/HIR, and AVM1 codegen behind the `swf` seam.

pub mod ast;
pub(crate) mod codegen;
pub(crate) mod definitions;
pub mod diag;
pub mod error;
pub(crate) mod global_types;
pub(crate) mod hir;
pub mod lexer;
pub mod parser;
pub mod pcode;
pub mod program;
pub mod provider;
pub(crate) mod resolver;
pub(crate) mod sources;
pub mod span;
pub mod swf_emit;
pub mod tokens;

pub use diag::{Diagnostic, Severity};
pub use error::Error;
pub use lexer::Lexer;
pub use parser::{parse_document, parse_tokens};
pub use program::{
    CompileOptions, CompiledProgram, OptimizationOptions, Program, ProgramBuilder, SwfOptions,
};
pub use provider::{FileSystemSourceProvider, InMemorySourceProvider, SourceProvider};
pub use span::{FileId, Span, Spanned};
pub use tokens::{Keyword, Operator, QuoteKind, Token, TokenKind};
