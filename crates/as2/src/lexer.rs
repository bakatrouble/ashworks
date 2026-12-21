//! AS2 lexer: logos token stream mapped onto Rascal token shapes.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/lexer.rs`,
//! `crates/rascal/src/internal/as2/lexer/operator.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: hand scanner rewritten
//! on logos (same versions/conventions as `asc-parser`'s lexer),
//! per lead decision (design §12). Token boundaries, keyword table,
//! operator table, comment/newline treatment and `@PCode` balanced
//! scanning follow upstream; recorded deviations are at the
//! `Unknown` fallback (logos yields one char; upstream consumed the
//! rest of the input) and unterminated strings (upstream's raw
//! slicing chops a trailing char; ours keeps the full interior).
//! Upstream's `@PCode` malformed-input panic becomes a token that
//! runs to EOF, surfacing later as a parse diagnostic.

use crate::span::{FileId, Span};
use crate::tokens::{Keyword, Operator, QuoteKind, Token, TokenKind};
use logos::{Lexer as LogosLexer, Logos};

/// Consume a block comment body after the opening `/*`: everything
/// through the first `*/`, or to EOF when unterminated (upstream
/// recovery: silently consume the rest).
fn block_comment_cb(lex: &mut LogosLexer<RawToken>) -> bool {
    let start = lex.span().end;
    let rest = &lex.source()[start..];
    match rest.find("*/") {
        Some(i) => lex.bump(i + 2),
        None => lex.bump(rest.len()),
    }
    true
}

/// Consume an `@PCode { … }` body with balanced-brace scanning
/// (upstream `lex_pcode`): depth-tracking over the remaining
/// source; an unterminated block runs to EOF.
fn pcode_cb(lex: &mut LogosLexer<RawToken>) -> bool {
    let start = lex.span().end;
    let rest = &lex.source()[start..];
    let mut depth = 0i32;
    let mut consume = rest.len();
    for (i, ch) in rest.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                if depth == 0 {
                    consume = i + 1;
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    lex.bump(consume);
    true
}

/// Raw logos tokens. Longest-match disambiguates overlaps (hex vs
/// decimal, float-with-leading-dot vs period, terminated vs
/// unterminated strings, multi-char operators vs prefixes).
#[derive(Logos, Debug, PartialEq, Clone, Copy)]
enum RawToken {
    #[regex(r"[ \t]+", logos::skip)]
    Whitespace,
    // Line comment eats its terminating newline too (upstream
    // `skip_line_comment` consumes through the `\n`), so no
    // `Newline` token follows a `//` comment.
    #[regex(r"//[^\n]*(?:\r\n|\n|\r)?", logos::skip, allow_greedy = true)]
    LineComment,
    #[regex(r"/\*", block_comment_cb)]
    BlockComment,
    #[regex(r"\r\n|\r|\n")]
    Newline,
    #[regex(r"0x[0-9a-fA-F]*")]
    HexInt,
    #[regex(r"[0-9]+(?:\.[0-9]*)?(?:[eE][+-]?[0-9]*)?")]
    DecNumber,
    #[regex(r"\.[0-9]+(?:[eE][+-]?[0-9]*)?")]
    LeadingDotFloat,
    #[regex(r"[_$A-Za-z][_$A-Za-z0-9]*")]
    Ident,
    #[regex(r#""(?:\\.|[^"\\\n])*""#)]
    #[regex(r#""(?:\\.|[^"\\\n])*"#)]
    DoubleString,
    #[regex(r"'(?:\\.|[^'\\\n])*'")]
    #[regex(r"'(?:\\.|[^'\\\n])*")]
    SingleString,
    #[regex(r"@PCode \{", pcode_cb)]
    PCode,
    #[token("@")]
    AtSign,
    #[token(">>>=")]
    OpBitShiftRightUnsignedAssign,
    #[token(">>")]
    OpBitShiftRight,
    #[token(">>>")]
    OpBitShiftRightUnsigned,
    #[token(">>=")]
    OpBitShiftRightAssign,
    #[token("<<=")]
    OpBitShiftLeftAssign,
    #[token("!==")]
    OpStrictNotEqual,
    #[token("===")]
    OpStrictEqual,
    #[token("++")]
    OpIncrement,
    #[token("--")]
    OpDecrement,
    #[token("+=")]
    OpAddAssign,
    #[token("*=")]
    OpMultiplyAssign,
    #[token("/=")]
    OpDivideAssign,
    #[token("-=")]
    OpSubAssign,
    #[token("%=")]
    OpModuloAssign,
    #[token("<<")]
    OpBitShiftLeft,
    #[token("&=")]
    OpBitAndAssign,
    #[token("|=")]
    OpBitOrAssign,
    #[token("^=")]
    OpBitXorAssign,
    #[token("<=")]
    OpLessThanEqual,
    #[token(">=")]
    OpGreaterThanEqual,
    #[token("==")]
    OpEqual,
    #[token("!=")]
    OpNotEqual,
    #[token("&&")]
    OpLogicalAnd,
    #[token("||")]
    OpLogicalOr,
    #[token("??")]
    OpNullCoalesce,
    #[token("+")]
    OpAdd,
    #[token("=")]
    OpAssign,
    #[token("-")]
    OpSub,
    #[token("/")]
    OpDivide,
    #[token("*")]
    OpMultiply,
    #[token("%")]
    OpModulo,
    #[token("&")]
    OpBitAnd,
    #[token("|")]
    OpBitOr,
    #[token("~")]
    OpBitNot,
    #[token("^")]
    OpBitXor,
    #[token("<")]
    OpLessThan,
    #[token(">")]
    OpGreaterThan,
    #[token("!")]
    OpLogicalNot,
    #[token("(")]
    OpenParen,
    #[token(")")]
    CloseParen,
    #[token(",")]
    Comma,
    #[token("{")]
    OpenBrace,
    #[token("}")]
    CloseBrace,
    #[token("[")]
    OpenBracket,
    #[token("]")]
    CloseBracket,
    #[token(";")]
    Semicolon,
    #[token("?")]
    Question,
    #[token(":")]
    Colon,
    #[token(".")]
    Period,
    #[token("#")]
    Hash,
}

/// Strip a leading U+FEFF byte-order mark (upstream `Lexer::new`
/// behavior; spans and raws are relative to the stripped source).
#[must_use]
pub fn strip_bom(source: &str) -> &str {
    source.strip_prefix('\u{FEFF}').unwrap_or(source)
}

/// AS2 lexer over a source string (upstream `Lexer` shape).
pub struct Lexer<'i> {
    inner: LogosLexer<'i, RawToken>,
    source: &'i str,
    file_id: FileId,
}

impl<'i> Lexer<'i> {
    #[must_use]
    pub fn new(input: &'i str, file_id: FileId) -> Self {
        let source = strip_bom(input);
        Self {
            inner: RawToken::lexer(source),
            source,
            file_id,
        }
    }

    /// Lex the whole input into a token vector.
    #[must_use]
    pub fn into_vec(self) -> Vec<Token<'i>> {
        self.collect()
    }
}

impl<'i> Iterator for Lexer<'i> {
    type Item = Token<'i>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let Ok(raw_token) = self.inner.next()? else {
                // Logos error: one-char (or error-span) unknown
                // token; the lexer has already advanced.
                let range = self.inner.span();
                let raw = &self.source[range.clone()];
                let span = Span::new_unchecked(range.start, range.end, self.file_id);
                return Some(Token::new(TokenKind::Unknown, span, raw));
            };
            let range = self.inner.span();
            let text = &self.source[range.clone()];
            let span = Span::new_unchecked(range.start, range.end, self.file_id);
            match raw_token {
                RawToken::BlockComment => {}
                RawToken::Ident => {
                    let kind = if let Some(keyword) = Keyword::from_text(text) {
                        TokenKind::Keyword(keyword)
                    } else {
                        TokenKind::Identifier
                    };
                    return Some(Token::new(kind, span, text));
                }
                RawToken::HexInt => {
                    return Some(Token::new(TokenKind::Integer, span, text));
                }
                RawToken::DecNumber => {
                    let kind = if text.contains('.') {
                        TokenKind::Float
                    } else {
                        TokenKind::Integer
                    };
                    return Some(Token::new(kind, span, text));
                }
                RawToken::LeadingDotFloat => {
                    return Some(Token::new(TokenKind::Float, span, text));
                }
                RawToken::DoubleString => {
                    return Some(Token::new(
                        TokenKind::String(QuoteKind::Double),
                        span,
                        string_interior(text, '"'),
                    ));
                }
                RawToken::SingleString => {
                    return Some(Token::new(
                        TokenKind::String(QuoteKind::Single),
                        span,
                        string_interior(text, '\''),
                    ));
                }
                RawToken::PCode => {
                    // "@PCode {" is 8 bytes; upstream's span starts
                    // after the prefix (and includes the closing
                    // brace), while `raw` is the interior text.
                    let interior = if text.ends_with('}') && text.len() >= 9 {
                        &text[8..text.len() - 1]
                    } else {
                        &text[8.min(text.len())..]
                    };
                    let pcode_span = Span::new_unchecked(range.start + 8, range.end, self.file_id);
                    return Some(Token::new(TokenKind::PCode, pcode_span, interior));
                }
                RawToken::AtSign => {
                    return Some(Token::new(TokenKind::Unknown, span, text));
                }
                RawToken::Newline => return Some(Token::new(TokenKind::Newline, span, text)),
                RawToken::OpenParen => {
                    return Some(Token::new(TokenKind::OpenParen, span, text));
                }
                RawToken::CloseParen => {
                    return Some(Token::new(TokenKind::CloseParen, span, text));
                }
                RawToken::Comma => return Some(Token::new(TokenKind::Comma, span, text)),
                RawToken::OpenBrace => {
                    return Some(Token::new(TokenKind::OpenBrace, span, text));
                }
                RawToken::CloseBrace => {
                    return Some(Token::new(TokenKind::CloseBrace, span, text));
                }
                RawToken::OpenBracket => {
                    return Some(Token::new(TokenKind::OpenBracket, span, text));
                }
                RawToken::CloseBracket => {
                    return Some(Token::new(TokenKind::CloseBracket, span, text));
                }
                RawToken::Semicolon => {
                    return Some(Token::new(TokenKind::Semicolon, span, text));
                }
                RawToken::Question => {
                    return Some(Token::new(TokenKind::Question, span, text));
                }
                RawToken::Colon => return Some(Token::new(TokenKind::Colon, span, text)),
                RawToken::Period => return Some(Token::new(TokenKind::Period, span, text)),
                RawToken::Hash => return Some(Token::new(TokenKind::Hash, span, text)),
                // Operators: one arm per token via the macro-like
                // mapping below (kept explicit for grep-ability).
                other => {
                    let op = operator_of(other)?;
                    return Some(Token::new(TokenKind::Operator(op), span, text));
                }
            }
        }
    }
}

/// Interior of a string token: between the quotes for a terminated
/// literal, after the opening quote for an unterminated one.
fn string_interior(text: &str, quote: char) -> &str {
    let body = text.strip_prefix(quote).unwrap_or(text);
    body.strip_suffix(quote).unwrap_or(body)
}

/// Map a raw operator token to the shared `Operator` enum.
fn operator_of(token: RawToken) -> Option<Operator> {
    Some(match token {
        RawToken::OpAdd => Operator::Add,
        RawToken::OpAssign => Operator::Assign,
        RawToken::OpAddAssign => Operator::AddAssign,
        RawToken::OpSub => Operator::Sub,
        RawToken::OpSubAssign => Operator::SubAssign,
        RawToken::OpDivide => Operator::Divide,
        RawToken::OpDivideAssign => Operator::DivideAssign,
        RawToken::OpMultiply => Operator::Multiply,
        RawToken::OpMultiplyAssign => Operator::MultiplyAssign,
        RawToken::OpModulo => Operator::Modulo,
        RawToken::OpModuloAssign => Operator::ModuloAssign,
        RawToken::OpIncrement => Operator::Increment,
        RawToken::OpDecrement => Operator::Decrement,
        RawToken::OpBitAnd => Operator::BitAnd,
        RawToken::OpBitAndAssign => Operator::BitAndAssign,
        RawToken::OpBitOr => Operator::BitOr,
        RawToken::OpBitOrAssign => Operator::BitOrAssign,
        RawToken::OpBitXor => Operator::BitXor,
        RawToken::OpBitXorAssign => Operator::BitXorAssign,
        RawToken::OpBitNot => Operator::BitNot,
        RawToken::OpBitShiftLeft => Operator::BitShiftLeft,
        RawToken::OpBitShiftLeftAssign => Operator::BitShiftLeftAssign,
        RawToken::OpBitShiftRight => Operator::BitShiftRight,
        RawToken::OpBitShiftRightAssign => Operator::BitShiftRightAssign,
        RawToken::OpBitShiftRightUnsigned => Operator::BitShiftRightUnsigned,
        RawToken::OpBitShiftRightUnsignedAssign => Operator::BitShiftRightUnsignedAssign,
        RawToken::OpEqual => Operator::Equal,
        RawToken::OpStrictEqual => Operator::StrictEqual,
        RawToken::OpNotEqual => Operator::NotEqual,
        RawToken::OpStrictNotEqual => Operator::StrictNotEqual,
        RawToken::OpLessThan => Operator::LessThan,
        RawToken::OpLessThanEqual => Operator::LessThanEqual,
        RawToken::OpGreaterThan => Operator::GreaterThan,
        RawToken::OpGreaterThanEqual => Operator::GreaterThanEqual,
        RawToken::OpLogicalAnd => Operator::LogicalAnd,
        RawToken::OpLogicalOr => Operator::LogicalOr,
        RawToken::OpLogicalNot => Operator::LogicalNot,
        RawToken::OpNullCoalesce => Operator::NullCoalesce,
        _ => return None,
    })
}

/// Tokenize `source` (BOM stripped internally; spans and raws are
/// relative to the stripped text, as upstream).
#[must_use]
pub fn tokenize(source: &str, file_id: FileId) -> Vec<Token<'_>> {
    Lexer::new(source, file_id).into_vec()
}
