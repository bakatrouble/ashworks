//! Comment trivia extraction shared by the trivia rules
//! (`empty-comment`, `missing-asdoc`): comments are not
//! tokens in `asc-frontend`'s lexer output — they live in
//! the gaps between tokens, split by the formatter's trivia
//! layer (`trivia::split_gap`). This module reconstructs
//! each comment's span (offset/length/line/column) from the
//! source and token offsets, in source order.

use crate::asformat::lint::{Diagnostic, LineCommentPosition, LintOptions, RuleId};
use crate::asformat::lint_checks::push_diag;
use crate::asformat::lint_suppress::Suppressions;
use crate::asformat::trivia::{Segment, split_gap};
use asc_frontend::lexer::{Span, Token};

/// One comment found in the trivia gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CommentInfo {
    pub(crate) span: Span,
    /// Verbatim comment text including delimiters.
    pub(crate) text: String,
    /// `true` for `//` line comments, `false` for block comments.
    pub(crate) line_comment: bool,
}

impl CommentInfo {
    /// Whether this is an ASDoc comment (`/** … */`, excluding
    /// the empty block comment `/**/`): Royale's lexer types
    /// these as `TOKEN_ASDOC_COMMENT`, distinct from plain
    /// multi-line comments.
    pub(crate) fn is_asdoc(&self) -> bool {
        !self.line_comment
            && self.text.starts_with("/**")
            && !self.text.starts_with("/**/")
            && self.text.len() > 4
    }
}

fn segment_text(segment: &Segment) -> &str {
    match segment {
        Segment::Whitespace(text)
        | Segment::LineComment(text)
        | Segment::BlockComment(text)
        | Segment::Other(text) => text,
    }
}

/// Every comment in the gaps of `toks` over `src`, in source
/// order. Unparseable gaps cannot occur (lint only runs on
/// parsed sources); a `split_gap` error yields the comments
/// collected so far.
pub(crate) fn comments_in(src: &str, toks: &[Token]) -> Vec<CommentInfo> {
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(src.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let span_at = |offset: usize, len: usize| {
        let line_idx = line_starts.partition_point(|start| *start <= offset) - 1;
        Span {
            offset,
            len,
            line: u32::try_from(line_idx + 1).unwrap_or(u32::MAX),
            column: u32::try_from(offset - line_starts[line_idx] + 1).unwrap_or(u32::MAX),
        }
    };
    let mut comments = Vec::new();
    let mut prev_end = 0usize;
    let mut gaps: Vec<(usize, usize)> = Vec::new();
    for tok in toks {
        gaps.push((prev_end, tok.span.offset));
        prev_end = tok.span.end();
    }
    gaps.push((prev_end, src.len()));
    for (gap_start, gap_end) in gaps {
        if gap_end <= gap_start {
            continue;
        }
        let Ok(segments) = split_gap(&src[gap_start..gap_end]) else {
            continue;
        };
        let mut cursor = gap_start;
        for segment in &segments {
            let text = segment_text(segment);
            let line_comment = matches!(segment, Segment::LineComment(_));
            if line_comment || matches!(segment, Segment::BlockComment(_)) {
                comments.push(CommentInfo {
                    span: span_at(cursor, text.len()),
                    text: text.to_string(),
                    line_comment,
                });
            }
            cursor += text.len();
        }
    }
    comments
}

/// `empty-comment`: a line comment whose text after `//` is
/// all whitespace, or a block comment whose inner text is
/// (Royale trims the delimiters and tests emptiness — an
/// ASDoc `/** … */` has `*` content and is not flagged here;
/// wholly-empty ASDoc is `missing-asdoc`'s domain).
pub(crate) fn check_empty_comments(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    comments: &[CommentInfo],
) {
    for comment in comments {
        let inner = if comment.line_comment {
            comment.text.strip_prefix("//").unwrap_or_default()
        } else {
            comment
                .text
                .strip_prefix("/*")
                .and_then(|rest| rest.strip_suffix("*/"))
                .unwrap_or_default()
        };
        if inner.trim().is_empty() {
            push_diag(
                opts,
                out,
                suppressions,
                RuleId::EmptyComment,
                comment.span,
                comment.span.offset,
                "Comment must not be empty".to_string(),
            );
        }
    }
}

/// `line-comment-position` (Royale token visitor over
/// single-line comments only — block/ASDoc comments never
/// count): in `Above` mode a comment sharing its line
/// with the previous significant token is flagged (a
/// file-leading comment with no previous token passes);
/// in `Beside` mode any comment *not* sharing the previous
/// token's line is flagged, including a file-leading
/// comment (Royale has no header exemption). Position is
/// the comment token.
pub(crate) fn check_line_comment_position(
    opts: &LintOptions,
    out: &mut Vec<Diagnostic>,
    suppressions: &Suppressions,
    toks: &[Token],
    comments: &[CommentInfo],
) {
    let Some(position) = opts.enum_value(RuleId::LineCommentPosition) else {
        return;
    };
    for comment in comments.iter().filter(|c| c.line_comment) {
        let beside = toks
            .iter()
            .rev()
            .find(|tok| tok.span.offset < comment.span.offset)
            .is_some_and(|tok| tok.span.line == comment.span.line);
        let fire = match position {
            LineCommentPosition::Above => beside,
            LineCommentPosition::Beside => !beside,
        };
        if fire {
            push_diag(
                opts,
                out,
                suppressions,
                RuleId::LineCommentPosition,
                comment.span,
                comment.span.offset,
                format!("Comment must be {} code", position.as_str()),
            );
        }
    }
}
