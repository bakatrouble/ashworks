//! `missing-asdoc` (FLEX-21 follow-up 3), mirroring
//! `MissingASDocRule`: public declarations (class, interface,
//! function definitions, variables — package scope and class
//! members) must carry a non-empty ASDoc comment (`/** … */`)
//! as the immediately preceding comment, with only attribute
//! keywords / metadata between it and the declaration.
//!
//! Attachment mirrors Royale's token-before-the-definition
//! test: the last comment before the declaration keyword
//! counts only when every token between it and the keyword
//! is an attribute — a plain comment in between breaks the
//! attachment (missing), an ASDoc comment attaches. Empty
//! ASDoc is reported at the comment (`EmptyASDoc` variant);
//! missing entirely at the declaration.
//!
//! `is_doc_comment_empty` replicates the Royale source
//! faithfully, including its loop bug: the Java loop reads
//! `lines[0]` on every iteration, so only the first line of
//! the comment body is ever examined — a conventional
//! multi-line ASDoc whose first line is blank is "empty" to
//! Royale and to this port (documented divergence-direction:
//! matching the reference bug beats diverging silently).

use crate::asformat::lint::RuleId;
use crate::asformat::lint_ast::AstLinter;
use crate::asformat::lint_checks::push_diag;
use crate::asformat::lint_comments::CommentInfo;
use asc_frontend::lexer::{Span, Token, TokenKind};

impl AstLinter<'_> {
    /// `missing-asdoc` for one declaration whose keyword
    /// starts at `kw_offset` (its `def.span` start) and whose
    /// node span is `node_span`. Gated on an explicit
    /// `public` attribute, as Royale's `hasNamespace("public")`.
    pub(crate) fn check_asdoc(&mut self, attrs: &asc_frontend::ast::Attrs, node_span: Span) {
        if !attrs.has_modifier(asc_frontend::ast::Modifiers::PUBLIC) {
            return;
        }
        match attached_comment(&self.comments, self.toks, node_span.offset) {
            Some(comment) if comment.is_asdoc() => {
                if is_asdoc_empty(&comment.text) {
                    push_diag(
                        self.opts,
                        self.out,
                        self.suppressions,
                        RuleId::MissingAsDoc,
                        comment.span,
                        node_span.offset,
                        "ASDoc comments must not be empty".to_string(),
                    );
                }
            }
            _ => {
                push_diag(
                    self.opts,
                    self.out,
                    self.suppressions,
                    RuleId::MissingAsDoc,
                    node_span,
                    node_span.offset,
                    "Public APIs must have ASDoc comments".to_string(),
                );
            }
        }
    }
}

/// The last comment ending at or before `kw_offset` such
/// that only attribute tokens (keywords, user-namespace
/// identifiers, `*`, or bracket-balanced metadata groups)
/// sit between it and `kw_offset`; `None` when any other
/// token intervenes (or no comment precedes).
fn attached_comment<'a>(
    comments: &'a [CommentInfo],
    toks: &[Token],
    kw_offset: usize,
) -> Option<&'a CommentInfo> {
    let comment = comments.iter().rev().find(|c| c.span.end() <= kw_offset)?;
    let mut depth = 0usize;
    for tok in toks
        .iter()
        .filter(|t| t.span.offset >= comment.span.end() && t.span.offset < kw_offset)
    {
        match tok.kind {
            TokenKind::LBracket => depth += 1,
            TokenKind::RBracket => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            TokenKind::KwPublic
            | TokenKind::KwPrivate
            | TokenKind::KwProtected
            | TokenKind::KwInternal
            | TokenKind::KwStatic
            | TokenKind::KwFinal
            | TokenKind::KwOverride
            | TokenKind::KwDynamic
            | TokenKind::KwNative
            | TokenKind::Star
            | TokenKind::Ident(_) => {}
            _ => return None,
        }
    }
    Some(comment)
}

/// Whether an ASDoc comment's body is empty, replicating
/// `MissingASDocRule.isDocCommentEmpty` including its
/// `lines[0]` loop bug (see module doc).
fn is_asdoc_empty(text: &str) -> bool {
    let body = text
        .strip_prefix("/**")
        .and_then(|rest| rest.strip_suffix("*/"))
        .unwrap_or_default();
    let first = body.lines().next().unwrap_or_default().trim();
    let first = first.strip_prefix('*').map_or(first, str::trim);
    first.is_empty()
}
