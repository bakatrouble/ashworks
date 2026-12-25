//! Token shapes and keyword tables (mirrors `Tokens.java`).

pub use super::lit_span::LitSpan;
use super::xml::{XmlCode, XmlMark};
use crate::diag::AscCode;
use ash_ast::xml::XmlDoc;
use ash_ids::Symbol;
use std::fmt;

/// Byte-offset + line/column span for one token or node (the type
/// lives in `ash-ast` with the AST; re-exported here).
pub use ash_ast::as3::Span;

/// All token shapes the chumsky parser accepts.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Eof,
    Ident(Symbol),
    /// Numeric literal (raw text): the payload is the token's own
    /// byte range in the source. Resolve with [`Token::number_text`].
    Number(LitSpan),
    /// String literal: the payload is the byte range of the raw
    /// contents between the quotes (escapes unprocessed). Resolve
    /// (with escape decoding) via [`Token::string_text`].
    Str(LitSpan),
    /// `/pattern/flags` — emitted only where a value is expected (mirrors
    /// `Scanner.slash_state`'s regex-vs-division lookback: division wins after
    /// ident/number/`)`/`}`/`]`; flags are the `g/i/m/s/x` subset).
    /// Payloads are source byte ranges; resolve with
    /// [`Token::regex_texts`].
    Regex {
        pattern: LitSpan,
        flags: LitSpan,
    },
    /// `<tag …>…</tag>` / `<>…</>` — emitted as one token where a primary is
    /// expected (the `LESSTHAN_TOKEN` → `parseXMLLiteral` decision happens here
    /// so `/` inside markup never lexes as division). `segs` splits markup
    /// text from `{…}` embedded sources.
    Xml {
        doc: XmlDoc<XmlCode>,
        is_list: bool,
        /// `kError_Lexical_NoMatchingTag` anchor at EOS (`Parser.java:1240-1244`).
        no_match: Option<XmlMark>,
    },
    // Punctuation / operators.
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Colon,
    ColonColon,
    Dot,
    DotDot,
    DotDotDot,
    Question,
    Arrow,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    PercentAssign,
    AmpAssign,
    PipeAssign,
    CaretAssign,
    ShlAssign,
    ShrAssign,
    ShrUAssign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusPlus,
    MinusMinus,
    EqEq,
    EqEqEq,
    BangEq,
    BangEqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Amp,
    AmpAmp,
    Pipe,
    PipePipe,
    Caret,
    Bang,
    Tilde,
    Shl,
    Shr,
    ShrU,
    // Keywords (subset of `Tokens.java` reserved words).
    KwAs,
    KwBreak,
    KwCase,
    KwCatch,
    KwClass,
    KwConst,
    KwContinue,
    KwDefault,
    KwDelete,
    KwDo,
    KwElse,
    KwExtends,
    KwFalse,
    KwFinally,
    KwFinal,
    KwFor,
    KwFunction,
    KwGet,
    KwIf,
    KwImplements,
    KwImport,
    KwIn,
    KwInclude,
    KwInstanceof,
    KwInterface,
    KwInternal,
    KwIs,
    KwNative,
    KwNew,
    KwNull,
    KwOverride,
    KwPackage,
    KwPrivate,
    KwProtected,
    KwPublic,
    KwReturn,
    KwSet,
    KwStatic,
    KwSuper,
    KwSwitch,
    KwThis,
    KwThrow,
    KwTrue,
    KwTry,
    KwUse,
    KwVar,
    KwVoid,
    KwWhile,
    KwWith,
    KwEach,
    KwNamespace,
    KwDynamic,
    KwTypeof,
    At,
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(kw) = self.keyword_text() {
            return write!(f, "'{kw}'");
        }
        match self {
            TokenKind::Eof => write!(f, "end of input"),
            TokenKind::Ident(s) => write!(f, "identifier `{s}`"),
            // Span-carried payloads carry no text without the source;
            // use `Token::number_text`/`Token::regex_texts` for it.
            TokenKind::Number(_) => write!(f, "number"),
            TokenKind::Str(_) => write!(f, "string"),
            TokenKind::Regex { .. } => write!(f, "regex"),
            TokenKind::Xml { is_list, .. } => {
                if *is_list {
                    write!(f, "XML list literal")
                } else {
                    write!(f, "XML literal")
                }
            }
            TokenKind::LParen => write!(f, "'('"),
            TokenKind::RParen => write!(f, "')'"),
            TokenKind::LBrace => write!(f, "'{{'"),
            TokenKind::RBrace => write!(f, "'}}'"),
            TokenKind::LBracket => write!(f, "'['"),
            TokenKind::RBracket => write!(f, "']'"),
            TokenKind::Semi => write!(f, "';'"),
            TokenKind::Comma => write!(f, "','"),
            TokenKind::Colon => write!(f, "':'"),
            TokenKind::ColonColon => write!(f, "'::'"),
            TokenKind::At => write!(f, "'@'"),
            TokenKind::Dot => write!(f, "'.'"),
            TokenKind::DotDot => write!(f, "'..'"),
            TokenKind::DotDotDot => write!(f, "'...'"),
            TokenKind::Question => write!(f, "'?'"),
            TokenKind::Arrow => write!(f, "'=>'"),
            TokenKind::Assign => write!(f, "'='"),
            _ => write!(f, "operator"),
        }
    }
}

/// A lexed token with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// True when a line terminator appeared just before this token (ASI hint,
    /// mirroring `Scanner.followsLineTerminator`).
    pub newline_before: bool,
}

/// Lexing failure with a human-readable message and offset.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[error("{line}:{column}: {message}")]
pub struct LexError {
    pub offset: usize,
    pub line: u32,
    pub column: u32,
    pub message: String,
    /// ASC code stamped at the failing scanner rule.
    pub code: AscCode,
    /// Offending source character for `UnexpectedCharacter` failures.
    pub found: Option<char>,
}

pub(crate) fn keyword(word: &str) -> Option<TokenKind> {
    let k = match word {
        "as" => TokenKind::KwAs,
        "break" => TokenKind::KwBreak,
        "case" => TokenKind::KwCase,
        "catch" => TokenKind::KwCatch,
        "class" => TokenKind::KwClass,
        "const" => TokenKind::KwConst,
        "continue" => TokenKind::KwContinue,
        "default" => TokenKind::KwDefault,
        "delete" => TokenKind::KwDelete,
        "do" => TokenKind::KwDo,
        "else" => TokenKind::KwElse,
        "extends" => TokenKind::KwExtends,
        "false" => TokenKind::KwFalse,
        "finally" => TokenKind::KwFinally,
        "final" => TokenKind::KwFinal,
        "for" => TokenKind::KwFor,
        "function" => TokenKind::KwFunction,
        "get" => TokenKind::KwGet,
        "if" => TokenKind::KwIf,
        "implements" => TokenKind::KwImplements,
        "import" => TokenKind::KwImport,
        "in" => TokenKind::KwIn,
        "include" => TokenKind::KwInclude,
        "instanceof" => TokenKind::KwInstanceof,
        "interface" => TokenKind::KwInterface,
        "internal" => TokenKind::KwInternal,
        "is" => TokenKind::KwIs,
        "native" => TokenKind::KwNative,
        "new" => TokenKind::KwNew,
        "null" => TokenKind::KwNull,
        "override" => TokenKind::KwOverride,
        "package" => TokenKind::KwPackage,
        "private" => TokenKind::KwPrivate,
        "protected" => TokenKind::KwProtected,
        "public" => TokenKind::KwPublic,
        "return" => TokenKind::KwReturn,
        "set" => TokenKind::KwSet,
        "static" => TokenKind::KwStatic,
        "super" => TokenKind::KwSuper,
        "switch" => TokenKind::KwSwitch,
        "this" => TokenKind::KwThis,
        "throw" => TokenKind::KwThrow,
        "true" => TokenKind::KwTrue,
        "try" => TokenKind::KwTry,
        "use" => TokenKind::KwUse,
        "var" => TokenKind::KwVar,
        "void" => TokenKind::KwVoid,
        "while" => TokenKind::KwWhile,
        "with" => TokenKind::KwWith,
        "each" => TokenKind::KwEach,
        "namespace" => TokenKind::KwNamespace,
        "dynamic" => TokenKind::KwDynamic,
        "typeof" => TokenKind::KwTypeof,
        _ => return None,
    };
    Some(k)
}

pub(crate) fn is_ident_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}

pub(crate) fn is_identifier_part_char(c: char) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

impl LexError {
    /// Attach the ASC code stamped by the emitting scanner rule.
    #[must_use]
    pub(crate) fn with_code(mut self, code: AscCode) -> Self {
        self.code = code;
        self
    }

    /// Attach the offending source character.
    #[must_use]
    pub(crate) fn with_found(mut self, found: Option<char>) -> Self {
        self.found = found;
        self
    }
}

/// Build a [`LexError`] at one position (small constructor for the scanner).
#[must_use]
pub(crate) fn lex_error(offset: usize, line: u32, column: u32, message: &str) -> LexError {
    LexError {
        offset,
        line,
        column,
        message: message.to_string(),
        code: AscCode::Uncoded,
        found: None,
    }
}

/// Bare `Syntax error.` at an offending character: stamps
/// [`AscCode::UnexpectedCharacter`] and carries the character.
#[must_use]
pub(crate) fn unexpected_char_error(
    offset: usize,
    line: u32,
    column: u32,
    found: Option<char>,
) -> LexError {
    lex_error(offset, line, column, "Syntax error.")
        .with_code(AscCode::UnexpectedCharacter)
        .with_found(found)
}

/// Saturating `usize` to `u32` for source positions: values past
/// `u32::MAX` clamp so offsets stay monotonic in later diagnostics.
#[must_use]
pub(crate) fn sat_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Build an output token with its span (the old `push` closure).
#[must_use]
pub(crate) fn push_token(
    kind: TokenKind,
    len: usize,
    start: usize,
    line: u32,
    col: u32,
    newline_before: bool,
) -> Token {
    Token {
        kind,
        span: Span {
            offset: start,
            len,
            line,
            column: col,
        },
        newline_before,
    }
}
