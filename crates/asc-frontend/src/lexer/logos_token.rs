//! Logos token definitions for ordinary ActionScript tokens.

use super::token::TokenKind;
use logos::Logos;

#[derive(Logos, Debug, PartialEq)]
pub(crate) enum RawToken {
    #[regex(r"[_$\p{Alphabetic}][_$\p{Alphabetic}0-9]*")]
    Identifier,
    // Optional trailing `i`/`u` suffix on hex integers (Java
    // `Scanner.java:861-866` hexinteger_state), lowercase only.
    #[regex(r"0[xX][0-9a-fA-F]+[iu]?")]
    // Optional trailing `m` (decimal) / `d` (double) suffix,
    // mirroring the Java scanner's numeric states
    // (`Scanner.java:835-841` zero state, `:917-921` integer,
    // `:946-949` fraction, `:993-997` exponent): lowercase only,
    // never on hex literals. Java ASC gates the suffixes on
    // `es4_numerics` (default off; `-m` in `ScriptCompiler.java:183,269`);
    // the port exposes no such switch (see `type_lattice.rs`
    // `is_numeric`) and accepts them unconditionally.
    // The `[iu]` alternative is integer-only (Java zero_state
    // `:834-841` and decimalinteger_state `:916-923`; fraction/
    // exponent states take no `i`/`u`, so `1.5i`/`1e3i` split
    // into number + identifier exactly as Java). One merged
    // pattern: Logos rejects overlapping same-priority regexes.
    #[regex(r"[0-9]+(?:[iu]|\.[0-9]*(?:[eE][+-]?[0-9]+)?[dm]?|(?:[eE][+-]?[0-9]+)?[dm]?)")]
    #[regex(r"\.[0-9]+([eE][+-]?[0-9]+)?[dm]?")]
    Number,
    #[regex(r"0[xX]", priority = 10)]
    InvalidHex,
    #[token("\"")]
    #[token("'")]
    Quote,
    #[token("...")]
    DotDotDot,
    #[token(">>>")]
    ShrU,
    #[token("===")]
    EqEqEq,
    #[token("!==")]
    BangEqEq,
    #[token("<<=")]
    ShlAssign,
    #[token(">>=")]
    ShrAssign,
    #[token(">>>=")]
    ShrUAssign,
    #[token("::")]
    ColonColon,
    #[token("..")]
    DotDot,
    #[token("=>")]
    Arrow,
    #[token("==")]
    EqEq,
    #[token("!=")]
    BangEq,
    #[token("<=")]
    LtEq,
    #[token(">=")]
    GtEq,
    #[token("&&")]
    AmpAmp,
    #[token("||")]
    PipePipe,
    #[token("<<")]
    Shl,
    #[token(">>")]
    Shr,
    #[token("++")]
    PlusPlus,
    #[token("--")]
    MinusMinus,
    #[token("+=")]
    PlusAssign,
    #[token("-=")]
    MinusAssign,
    #[token("*=")]
    StarAssign,
    #[token("/=")]
    SlashAssign,
    #[token("%=")]
    PercentAssign,
    #[token("&=")]
    AmpAssign,
    #[token("|=")]
    PipeAssign,
    #[token("^=")]
    CaretAssign,
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,
    #[token("@")]
    At,
    #[token(";")]
    Semi,
    #[token(",")]
    Comma,
    #[token(":")]
    Colon,
    #[token(".")]
    Dot,
    #[token("?")]
    Question,
    #[token("=")]
    Assign,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("&")]
    Amp,
    #[token("|")]
    Pipe,
    #[token("^")]
    Caret,
    #[token("!")]
    Bang,
    #[token("~")]
    Tilde,
}

impl RawToken {
    pub(crate) fn punctuation(self) -> Option<TokenKind> {
        Some(match self {
            Self::DotDotDot => TokenKind::DotDotDot,
            Self::ShrU => TokenKind::ShrU,
            Self::EqEqEq => TokenKind::EqEqEq,
            Self::BangEqEq => TokenKind::BangEqEq,
            Self::ShlAssign => TokenKind::ShlAssign,
            Self::ShrAssign => TokenKind::ShrAssign,
            Self::ShrUAssign => TokenKind::ShrUAssign,
            Self::ColonColon => TokenKind::ColonColon,
            Self::DotDot => TokenKind::DotDot,
            Self::Arrow => TokenKind::Arrow,
            Self::EqEq => TokenKind::EqEq,
            Self::BangEq => TokenKind::BangEq,
            Self::LtEq => TokenKind::LtEq,
            Self::GtEq => TokenKind::GtEq,
            Self::AmpAmp => TokenKind::AmpAmp,
            Self::PipePipe => TokenKind::PipePipe,
            Self::Shl => TokenKind::Shl,
            Self::Shr => TokenKind::Shr,
            Self::PlusPlus => TokenKind::PlusPlus,
            Self::MinusMinus => TokenKind::MinusMinus,
            Self::PlusAssign => TokenKind::PlusAssign,
            Self::MinusAssign => TokenKind::MinusAssign,
            Self::StarAssign => TokenKind::StarAssign,
            Self::SlashAssign => TokenKind::SlashAssign,
            Self::PercentAssign => TokenKind::PercentAssign,
            Self::AmpAssign => TokenKind::AmpAssign,
            Self::PipeAssign => TokenKind::PipeAssign,
            Self::CaretAssign => TokenKind::CaretAssign,
            Self::LParen => TokenKind::LParen,
            Self::RParen => TokenKind::RParen,
            Self::LBrace => TokenKind::LBrace,
            Self::RBrace => TokenKind::RBrace,
            Self::LBracket => TokenKind::LBracket,
            Self::RBracket => TokenKind::RBracket,
            Self::At => TokenKind::At,
            Self::Semi => TokenKind::Semi,
            Self::Comma => TokenKind::Comma,
            Self::Colon => TokenKind::Colon,
            Self::Dot => TokenKind::Dot,
            Self::Question => TokenKind::Question,
            Self::Assign => TokenKind::Assign,
            Self::Plus => TokenKind::Plus,
            Self::Minus => TokenKind::Minus,
            Self::Star => TokenKind::Star,
            Self::Slash => TokenKind::Slash,
            Self::Percent => TokenKind::Percent,
            Self::Lt => TokenKind::Lt,
            Self::Gt => TokenKind::Gt,
            Self::Amp => TokenKind::Amp,
            Self::Pipe => TokenKind::Pipe,
            Self::Caret => TokenKind::Caret,
            Self::Bang => TokenKind::Bang,
            Self::Tilde => TokenKind::Tilde,
            Self::Identifier | Self::Number | Self::InvalidHex | Self::Quote => return None,
        })
    }
}
