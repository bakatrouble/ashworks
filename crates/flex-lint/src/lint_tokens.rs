//! Token-stream rules: `empty-statement`, `no-leading-zero`,
//! `no-sparse-array`, and `no-with`.
//!
//! `empty-statement` and `no-with` mirror Royale's token visitors
//! of the same names (`EmptyStatementRule`, `NoWithRule` in
//! `apache/royale-compiler`'s linter): a semicolon whose previous
//! significant token is start-of-input, `;`, or `{` is an empty
//! statement; every `with` keyword token is flagged. Tokens here
//! carry no comments (the lexer skips them), so "previous token"
//! is the previous significant token by construction.
//!
//! Two deliberate refinements over a literal Royale port, both
//! pinned by tests and documented in
//! `docs/workflow/formatter-linter.md`:
//!
//! - Semicolons inside parentheses are never empty statements:
//!   in parseable AS3 they are `for`-header separators, and the
//!   parser produces no `StmtKind::Empty` for them, while Royale's
//!   token stream marks such separators implicit (which its rule
//!   skips).
//! - `no-leading-zero` tests the raw literal text (`0` followed
//!   by a digit) instead of Royale's canonical numeric value,
//!   whose `toString()` cannot distinguish `0123` from `123` and
//!   would flag `0` and `0.5` as well.

use crate::lint::{Diagnostic, LintOptions, RuleId};
use crate::lint_suppress::Suppressions;
use crate::spacing::value_like;
use asc_parser::lexer::{Span, Token, TokenKind};

/// One open bracket while scanning. Only `[` frames carry sparse
/// state; the others exist so commas are attributed to the
/// innermost enclosing bracket.
#[derive(Clone, Copy, Debug)]
enum Frame {
    Paren,
    Brace,
    Bracket(BracketFrame),
}

/// Sparse-array state for one `[...]` frame.
#[derive(Clone, Copy, Debug)]
struct BracketFrame {
    /// Array literal (vs. indexing/member brackets).
    literal: bool,
    /// `[` token span (the Royale problem sits on the literal).
    span: Span,
    /// No element has been seen since the last `,` (or `[`).
    expect_element: bool,
    /// The one-per-literal diagnostic was already emitted.
    reported: bool,
}

/// Run the token-level rules over one token stream (which the
/// caller obtained from a successful parse, so brackets balance
/// and the stream ends with `Eof`).
pub(crate) fn lint_tokens(
    toks: &[Token],
    src: &str,
    opts: &LintOptions,
    suppressions: &Suppressions,
    out: &mut Vec<Diagnostic>,
) {
    let mut frames: Vec<Frame> = Vec::new();
    for (i, tok) in toks.iter().enumerate() {
        if matches!(tok.kind, TokenKind::Eof) {
            break;
        }
        let prev = if i == 0 { None } else { toks.get(i - 1) };
        if !matches!(tok.kind, TokenKind::Comma | TokenKind::RBracket) {
            mark_element(&mut frames);
        }
        match &tok.kind {
            TokenKind::KwWith => {
                if opts.is_enabled(RuleId::NoWith) && !suppressions.suppressed_at(tok.span.offset) {
                    out.push(Diagnostic::at(
                        RuleId::NoWith,
                        tok.span,
                        "Must not use 'with' statement".to_string(),
                    ));
                }
            }
            TokenKind::Number(span) => {
                let text = span.text(src);
                if opts.is_enabled(RuleId::NoLeadingZero)
                    && has_leading_zero(text)
                    && !suppressions.suppressed_at(tok.span.offset)
                {
                    out.push(Diagnostic::at(
                        RuleId::NoLeadingZero,
                        tok.span,
                        format!("Must remove leading zeros from numeric literal '{text}'"),
                    ));
                }
            }
            TokenKind::Semi => {
                if opts.is_enabled(RuleId::EmptyStatement)
                    && !frames.iter().any(|f| matches!(f, Frame::Paren))
                    && is_empty_semicolon(prev)
                    && !suppressions.suppressed_at(tok.span.offset)
                {
                    out.push(Diagnostic::at(
                        RuleId::EmptyStatement,
                        tok.span,
                        "Statement must not be empty".to_string(),
                    ));
                }
            }
            TokenKind::Comma => {
                check_sparse_comma(&mut frames, opts, suppressions, out);
            }
            TokenKind::LParen => frames.push(Frame::Paren),
            TokenKind::RParen => pop(&mut frames, Frame::Paren),
            TokenKind::LBrace => frames.push(Frame::Brace),
            TokenKind::RBrace => pop(&mut frames, Frame::Brace),
            TokenKind::LBracket => {
                let literal = !prev.is_some_and(|p| value_like(&p.kind));
                frames.push(Frame::Bracket(BracketFrame {
                    literal,
                    span: tok.span,
                    expect_element: true,
                    reported: false,
                }));
            }
            TokenKind::RBracket => pop(
                &mut frames,
                Frame::Bracket(BracketFrame {
                    literal: false,
                    span: tok.span,
                    expect_element: true,
                    reported: false,
                }),
            ),
            _ => {}
        }
    }
}

/// Pop the bracket frame for a closer. A mismatched closer (only
/// reachable if the prior parse gate was bypassed) is ignored
/// rather than panicking.
fn pop(frames: &mut Vec<Frame>, frame: Frame) {
    let frame_matches = matches!(
        (frames.last(), &frame),
        (Some(Frame::Paren), Frame::Paren)
            | (Some(Frame::Brace), Frame::Brace)
            | (Some(Frame::Bracket(_)), Frame::Bracket(_))
    );
    if frame_matches {
        frames.pop();
    }
}

/// The token just consumed starts an element of the innermost
/// array literal, if any.
fn mark_element(frames: &mut [Frame]) {
    if let Some(Frame::Bracket(frame)) = frames.last_mut()
        && frame.literal
    {
        frame.expect_element = false;
    }
}

/// A comma directly attributed to an array-literal frame: a hole
/// when no element preceded it (leading `[,`, or `,,`). A comma
/// after an element is a separator (the trailing-comma case is
/// closed by `]` with no hole).
fn check_sparse_comma(
    frames: &mut [Frame],
    opts: &LintOptions,
    suppressions: &Suppressions,
    out: &mut Vec<Diagnostic>,
) {
    let Some(Frame::Bracket(frame)) = frames.last_mut() else {
        return;
    };
    if !frame.literal {
        return;
    }
    if frame.expect_element
        && !frame.reported
        && opts.is_enabled(RuleId::NoSparseArray)
        && !suppressions.suppressed_at(frame.span.offset)
    {
        out.push(Diagnostic::at(
            RuleId::NoSparseArray,
            frame.span,
            "Array literals must not be sparse".to_string(),
        ));
        frame.reported = true;
    }
    frame.expect_element = true;
}

/// Royale's empty-statement previous-token test.
fn is_empty_semicolon(prev: Option<&Token>) -> bool {
    match prev {
        None => true,
        Some(tok) => matches!(tok.kind, TokenKind::Semi | TokenKind::LBrace),
    }
}

/// Raw-text leading zero: `0` followed by a digit (`0123`,
/// `00.5`). `0`, `0.5`, `0e1`, and hex `0x…` are clean.
fn has_leading_zero(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 2 && bytes[0] == b'0' && bytes[1].is_ascii_digit()
}

/// Span of the `ordinal`-th (0-based) object-literal key token
/// named `name` directly inside the object at `obj` — the
/// position the AST cannot give (`ObjectKey` carries no span in
/// `asc-frontend`; see `ast/expr.rs`). Only keys at the object's
/// own bracket depth count, and only `ident:`/`"str":` spellings
/// (matching the `no-duplicate-keys` participation rule).
pub(crate) fn object_key_span(
    toks: &[Token],
    src: &str,
    obj: Span,
    name: &str,
    ordinal: usize,
) -> Option<Span> {
    let mut depth: i32 = 0;
    let mut seen = 0usize;
    for (i, tok) in toks.iter().enumerate() {
        if tok.span.offset < obj.offset {
            continue;
        }
        if tok.span.offset >= obj.end() {
            break;
        }
        match tok.kind {
            TokenKind::LBrace | TokenKind::LBracket | TokenKind::LParen => {
                depth += 1;
            }
            TokenKind::RBrace | TokenKind::RBracket | TokenKind::RParen => {
                depth -= 1;
            }
            _ => {
                if depth == 1 && is_key_token(toks, src, i, name) {
                    if seen == ordinal {
                        return Some(tok.span);
                    }
                    seen += 1;
                }
            }
        }
    }
    None
}

/// Whether token `i` is a `name:` key (`ident` or string form,
/// followed by `:`).
fn is_key_token(toks: &[Token], src: &str, i: usize, name: &str) -> bool {
    let named = match &toks[i].kind {
        TokenKind::Ident(s) => s.as_str() == name,
        TokenKind::Str(_) => toks[i].string_text(src).is_some_and(|s| &*s == name),
        _ => false,
    };
    named && matches!(toks.get(i + 1).map(|t| &t.kind), Some(TokenKind::Colon))
}
