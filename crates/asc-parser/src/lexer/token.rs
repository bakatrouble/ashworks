//! Token shapes and keyword tables (mirrors `Tokens.java`).

use super::xml::{XmlMark, XmlSeg};
use crate::diag::AscCode;
pub use flex_ids::Symbol;
use std::fmt;

/// Byte-offset + line/column span for one token or node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub offset: usize,
    pub len: usize,
    pub line: u32,
    pub column: u32,
}

impl Span {
    #[must_use]
    pub fn end(&self) -> usize {
        self.offset + self.len
    }
}

/// All token shapes the spike parser accepts.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Eof,
    Ident(Symbol),
    Number(String),
    Str(String),
    /// `/pattern/flags` — emitted only where a value is expected (mirrors
    /// `Scanner.slash_state`'s regex-vs-division lookback: division wins after
    /// ident/number/`)`/`}`/`]`; flags are the `g/i/m/s/x` subset).
    Regex {
        pattern: String,
        flags: String,
    },
    /// `<tag …>…</tag>` / `<>…</>` — emitted as one token where a primary is
    /// expected (the `LESSTHAN_TOKEN` → `parseXMLLiteral` decision happens here
    /// so `/` inside markup never lexes as division). `segs` splits markup
    /// text from `{…}` embedded sources.
    Xml {
        segs: Vec<XmlSeg>,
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

impl TokenKind {
    /// Keyword text, if this kind is a keyword.
    #[must_use]
    pub fn keyword_text(&self) -> Option<&'static str> {
        let s = match self {
            TokenKind::KwAs => "as",
            TokenKind::KwBreak => "break",
            TokenKind::KwCase => "case",
            TokenKind::KwCatch => "catch",
            TokenKind::KwClass => "class",
            TokenKind::KwConst => "const",
            TokenKind::KwContinue => "continue",
            TokenKind::KwDefault => "default",
            TokenKind::KwDelete => "delete",
            TokenKind::KwDo => "do",
            TokenKind::KwElse => "else",
            TokenKind::KwExtends => "extends",
            TokenKind::KwFalse => "false",
            TokenKind::KwFinally => "finally",
            TokenKind::KwFinal => "final",
            TokenKind::KwFor => "for",
            TokenKind::KwFunction => "function",
            TokenKind::KwGet => "get",
            TokenKind::KwIf => "if",
            TokenKind::KwImplements => "implements",
            TokenKind::KwImport => "import",
            TokenKind::KwIn => "in",
            TokenKind::KwInclude => "include",
            TokenKind::KwInstanceof => "instanceof",
            TokenKind::KwInterface => "interface",
            TokenKind::KwInternal => "internal",
            TokenKind::KwIs => "is",
            TokenKind::KwNative => "native",
            TokenKind::KwNew => "new",
            TokenKind::KwNull => "null",
            TokenKind::KwOverride => "override",
            TokenKind::KwPackage => "package",
            TokenKind::KwPrivate => "private",
            TokenKind::KwProtected => "protected",
            TokenKind::KwPublic => "public",
            TokenKind::KwReturn => "return",
            TokenKind::KwSet => "set",
            TokenKind::KwStatic => "static",
            TokenKind::KwSuper => "super",
            TokenKind::KwSwitch => "switch",
            TokenKind::KwThis => "this",
            TokenKind::KwThrow => "throw",
            TokenKind::KwTrue => "true",
            TokenKind::KwTry => "try",
            TokenKind::KwUse => "use",
            TokenKind::KwVar => "var",
            TokenKind::KwVoid => "void",
            TokenKind::KwWhile => "while",
            TokenKind::KwWith => "with",
            TokenKind::KwEach => "each",
            TokenKind::KwNamespace => "namespace",
            TokenKind::KwDynamic => "dynamic",
            TokenKind::KwTypeof => "typeof",
            _ => return None,
        };
        Some(s)
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(kw) = self.keyword_text() {
            return write!(f, "'{kw}'");
        }
        match self {
            TokenKind::Eof => write!(f, "end of input"),
            TokenKind::Ident(s) => write!(f, "identifier `{s}`"),
            TokenKind::Number(s) => write!(f, "number `{s}`"),
            TokenKind::Str(_) => write!(f, "string"),
            TokenKind::Regex { pattern, flags } => write!(f, "regex `/{pattern}/{flags}`"),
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

pub(crate) fn is_ident_part(c: char) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

impl LexError {
    /// Attach the ASC code stamped by the emitting scanner rule.
    #[must_use]
    pub(crate) fn with_code(mut self, code: AscCode) -> Self {
        self.code = code;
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
    }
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
