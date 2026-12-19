//! Same-line separator rules between two pieces (tokens or comments).
//!
//! The formatter is token-based (like Royale's `ASTokenFormatter`),
//! so it has no AST to tell a prefix `++` from a postfix one or a
//! unary `-` from a binary one. The rules are therefore conservative:
//! collapse any run to at most one space, remove it only for pairs
//! that are safe in every context, and never merge two tokens into a
//! different token. The cost is visible in unary expressions
//! (`return - 1;`): harmless, valid, and idempotent, and documented
//! as a slice-1 gap in `docs/workflow/formatter-linter.md`.

use asc_frontend::lexer::TokenKind;

/// What kind of piece this is (comments and stray trivia are distinct
/// so the caller can apply its own spacing for them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceClass {
    Token,
    Comment,
    Other,
}

/// The facts about one piece that spacing decisions need.
#[derive(Clone, Copy, Debug)]
pub struct PieceInfo<'a> {
    pub class: PieceClass,
    /// The token kind, for token pieces.
    pub kind: Option<&'a TokenKind>,
    /// First character of the piece text.
    pub first: Option<char>,
    /// Last character of the piece text.
    pub last: Option<char>,
    /// True for a `;` token piece inside a for-header's
    /// parens (FU18 for-semicolon spacing gate; set by the
    /// lowering, which tracks the paren stack).
    pub for_semi: bool,
}

/// FU18 Royale spacing options (`FormatterSettings`
/// defaults: all true except anonymous-function).
#[derive(Clone, Copy, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirror of the four independent FormatOptions switches"
)]
pub struct SpacingOptions {
    pub after_for_semicolon: bool,
    pub after_control_flow_keywords: bool,
    pub after_anonymous_function_keyword: bool,
    pub after_comma: bool,
}

impl<'a> PieceInfo<'a> {
    /// A token piece.
    #[must_use]
    pub fn token(kind: &'a TokenKind, text: &str) -> Self {
        Self {
            class: PieceClass::Token,
            kind: Some(kind),
            first: text.chars().next(),
            last: text.chars().last(),
            for_semi: false,
        }
    }

    /// A comment piece (`// …` or `/* … */`, kept verbatim).
    #[must_use]
    pub fn comment(text: &str) -> Self {
        Self {
            class: PieceClass::Comment,
            kind: None,
            first: text.chars().next(),
            last: text.chars().last(),
            for_semi: false,
        }
    }

    /// Any other trivia piece (BOM, C0 control): glued verbatim.
    #[must_use]
    pub fn other(text: &str) -> Self {
        Self {
            class: PieceClass::Other,
            kind: None,
            first: text.chars().next(),
            last: text.chars().last(),
            for_semi: false,
        }
    }
}

/// True when a token kind behaves like a completed value on its left
/// (so `(` or `[` after it is a call/index, not a grouping). Shared
/// with the linter's array-literal bracket test.
pub(crate) fn value_like(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Ident(_)
            | TokenKind::Number(_)
            | TokenKind::Str(_)
            | TokenKind::Regex { .. }
            | TokenKind::Xml { .. }
            | TokenKind::RParen
            | TokenKind::RBracket
            | TokenKind::KwThis
            | TokenKind::KwSuper
            | TokenKind::KwTrue
            | TokenKind::KwFalse
            | TokenKind::KwNull
    )
}

/// True when joining `prev_last` and `cur_first` with no space could
/// lex as a different token (or a comment): `+`+`+` → `++`,
/// `/` + `/re/` → a line comment, `1` + `.` → a dotted number, …
fn merge_danger(prev_last: char, cur_first: char) -> bool {
    let ident_part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    if ident_part(prev_last) && ident_part(cur_first) {
        return true;
    }
    if prev_last == '.' && cur_first.is_ascii_digit() {
        return true;
    }
    // The grouped arms slightly over-approximate (`+` followed by
    // `-` also forces a space), which the default spacing rule
    // would choose anyway; under-approximating would be the hazard.
    matches!(
        (prev_last, cur_first),
        ('+' | '-', '+' | '-' | '=')
            | ('<' | '>', '<' | '>' | '=')
            | ('&' | '|', '&' | '|' | '=')
            | ('/', '/' | '*' | '=')
            | ('*' | '%' | '^' | '!' | '=', '=')
            | ('.', '.')
            | (':', ':')
    )
}

/// FU18 option gates for the pairs Royale's
/// `requiredSpace` sites govern; `None` = default rules.
fn option_space(
    prev_kind: Option<&TokenKind>,
    cur_kind: Option<&TokenKind>,
    prev_for_semi: bool,
    opts: SpacingOptions,
) -> Option<bool> {
    if matches!(cur_kind, Some(TokenKind::LParen)) {
        if matches!(prev_kind, Some(TokenKind::KwFunction)) {
            return Some(opts.after_anonymous_function_keyword);
        }
        if matches!(
            prev_kind,
            Some(
                TokenKind::KwIf
                    | TokenKind::KwFor
                    | TokenKind::KwWhile
                    | TokenKind::KwWith
                    | TokenKind::KwCatch
                    | TokenKind::KwSwitch
            )
        ) {
            return Some(opts.after_control_flow_keywords);
        }
    }
    if matches!(prev_kind, Some(TokenKind::Comma)) {
        return Some(opts.after_comma);
    }
    if matches!(prev_kind, Some(TokenKind::Semi)) && prev_for_semi {
        return Some(opts.after_for_semicolon);
    }
    None
}

/// Separator between two pieces on the same line: `true` = exactly
/// one space, `false` = nothing.
pub fn need_space(prev: &PieceInfo<'_>, cur: &PieceInfo<'_>, opts: &SpacingOptions) -> bool {
    if prev.class == PieceClass::Other || cur.class == PieceClass::Other {
        return false;
    }
    if prev.class == PieceClass::Comment || cur.class == PieceClass::Comment {
        // Comments on the same line get exactly one space around them.
        return true;
    }
    let (Some(prev_last), Some(cur_first)) = (prev.last, cur.first) else {
        return false;
    };
    if merge_danger(prev_last, cur_first) {
        return true;
    }
    let (prev_kind, cur_kind) = (prev.kind, cur.kind);
    // `1 .toString()`: a space before `.` after a number is load-bearing.
    if matches!(cur_kind, Some(TokenKind::Dot)) && matches!(prev_kind, Some(TokenKind::Number(_))) {
        return true;
    }
    // No space before closers and delimiters.
    if matches!(
        cur_kind,
        Some(
            TokenKind::Semi
                | TokenKind::Comma
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::Colon
                | TokenKind::Dot
                | TokenKind::ColonColon
                | TokenKind::DotDot
                | TokenKind::DotDotDot
        )
    ) {
        return false;
    }
    // Calls and indexing hug a preceding value.
    if matches!(cur_kind, Some(TokenKind::LParen | TokenKind::LBracket))
        && prev_kind.is_some_and(value_like)
    {
        return false;
    }
    // Postfix `++`/`--` hug a preceding value.
    if matches!(cur_kind, Some(TokenKind::PlusPlus | TokenKind::MinusMinus))
        && prev_kind.is_some_and(value_like)
    {
        return false;
    }
    // FU18 option gates (Royale `ASTokenFormatter`
    // requiredSpace sites), after the safety rules above
    // so gates can only remove the default space.
    if let Some(space) = option_space(prev_kind, cur_kind, prev.for_semi, *opts) {
        return space;
    }
    // No space after openers and prefix-only operators.
    !matches!(
        prev_kind,
        Some(
            TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::Dot
                | TokenKind::ColonColon
                | TokenKind::DotDot
                | TokenKind::DotDotDot
                | TokenKind::At
                | TokenKind::Bang
                | TokenKind::Tilde
                | TokenKind::PlusPlus
                | TokenKind::MinusMinus
        )
    )
}
