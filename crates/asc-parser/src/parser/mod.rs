//! ASC parser: the Chumsky grammar is the sole parser (the
//! retired handwritten recursive-descent parser and the
//! `ASC_PARSER`/`chumsky-chumsky` switches). The grammar in
//! [`chumsky`] runs over the Logos token stream from
//! [`crate::lexer`] and produces the shared [`crate::ast`] nodes.
//!
//! Grammar covered: program, package, import/include,
//! class/interface,
//! function, var/const, blocks, `if/while/do/for/switch/try/
//! return/break/continue/throw/with`, full expressions
//! (assignment → postfix → primary, `new`/call/member,
//! array/object literals, `?:`, `as/is/instanceof/in`, `typeof`),
//! member forms (`.b`, `..b`, `.@b`, `.@ns::b`, `.(cond)`, `.<T>`,
//! `[e]`, `ns::b`, `(e)::b`, `@[e]`), `new Vector.<T>(…)` /
//! `new <T>[…]`, E4X XML literals, and `CONFIG::name` define
//! splicing through [`define_parse`].

use crate::ast::Program;
use crate::diag::AscCode;

pub mod chumsky;
pub mod define_parse;

pub use crate::trivia::{parse_all_with_trivia, parse_with_trivia};
pub use define_parse::{
    parse_all_with_defines, parse_mxml_script, parse_script_body_all,
    parse_script_body_all_with_defines, parse_script_body_with_defines, parse_with_defines,
};

/// Parse failure with a source position.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("{line}:{column}: {message}")]
pub struct ParseError {
    pub offset: usize,
    pub line: u32,
    pub column: u32,
    pub message: String,
    /// ASC code stamped at the failing production, so recovery
    /// decisions never have to parse `message`.
    pub code: AscCode,
    /// Offending source character for a lexical failure (stamped by
    /// `LexError::found` and preserved through tokenize → parse);
    /// `None` for syntactic diagnostics.
    pub found: Option<char>,
}

pub(crate) type PResult<T> = Result<T, ParseError>;

/// Parse a full compilation unit (mirrors `Parser.parseProgram`).
pub fn parse(src: &str) -> PResult<Program> {
    chumsky::dispatch_parse(src)
}

/// Parse a full compilation unit collecting *every* syntax
/// diagnostic (mirrors the reference, which reports all errors
/// instead of bailing on the first). Statement-level recovery: a
/// failed item is recorded and skipped to the next boundary, so
/// burst inputs yield one error per broken statement. Returns `Ok`
/// only when no error was recorded.
///
/// The compiler driver adopts this for every user-code stage
/// (`flex-compiler-core` ASC/MXML adapters and the generated-code
/// pass); `parse` remains the single-error form for internal
/// callers that probe already-validated text.
pub fn parse_all(src: &str) -> Result<Program, Vec<ParseError>> {
    chumsky::dispatch_parse_all(src)
}
