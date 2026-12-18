//! `// @linter:off` / `// @linter:on` suppression directives
//! (FLEX-21 slice 3).
//!
//! Mirrors Royale's `ASLinter` (`apache/royale-compiler`, linter
//! module, `develop` branch): the constants are exactly
//! `@linter:off` / `@linter:on`, and a comment counts only when
//! its whole text — delimiters stripped, then trimmed — equals a
//! tag. Extra words, a missing colon (`@linteroff`), different
//! case, or an ASDoc opener (`/**`, whose inner text starts with
//! `*`) therefore do not count. Both `//` and `/* … */` comments
//! count. A directive disables *all* rules (there is no per-rule
//! spelling) from that comment until the next `@linter:on`, or
//! to end of file when unbalanced; an `@linter:on` with no
//! preceding off is a no-op.
//!
//! Royale applies the state two ways, and so does this module:
//! token visitors toggle in-stream as `_off`/`_on` comment tokens
//! pass them, while node visitors look at the nearest tag comment
//! *before the node*. Here both collapse to one rule — a finding
//! is suppressed when the last directive strictly before its
//! suppression point is an off — with the point chosen per rule
//! by the callers: the token itself for token rules, the node's
//! start (`if` keyword, binary expression, object literal) for
//! AST rules. A directive embedded inside a node, after its
//! start but before the diagnostic position, thus does not
//! suppress that node's finding, exactly as in Royale.
//!
//! Comments are recovered from the trivia gaps between token
//! spans (`trivia::split_gap`), the same lossless layer the
//! formatter uses: comment-like text inside string literals is
//! token text, never a gap, so it can never be a directive.

use crate::asformat::trivia::{Segment, split_gap};
use asc_frontend::lexer::{Token, TokenKind};

/// Royale's `LINTER_TAG_OFF` in `ASLinter.java`.
const TAG_OFF: &str = "@linter:off";
/// Royale's `LINTER_TAG_ON` in `ASLinter.java`.
const TAG_ON: &str = "@linter:on";

/// The directives in one source file, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Suppressions {
    /// `(byte offset of the comment, is_off)`, ascending by offset.
    directives: Vec<(usize, bool)>,
}

impl Suppressions {
    /// Collect every directive comment in `src`. The caller has
    /// already lexed/parsed successfully, so every gap classifies;
    /// a gap that somehow does not is skipped rather than panicking.
    pub(crate) fn from_source(src: &str, toks: &[Token]) -> Self {
        let mut directives = Vec::new();
        let mut prev_end = 0usize;
        for tok in toks {
            if matches!(tok.kind, TokenKind::Eof) {
                break;
            }
            collect_gap(&src[prev_end..tok.span.offset], prev_end, &mut directives);
            prev_end = tok.span.end();
        }
        collect_gap(&src[prev_end..], prev_end, &mut directives);
        Self { directives }
    }

    /// Whether linting is off at `point`: the last directive
    /// strictly before it is `@linter:off`. This is Royale's
    /// nearest-preceding-tag test for node visitors and its
    /// in-stream toggle for token visitors, stated once.
    pub(crate) fn suppressed_at(&self, point: usize) -> bool {
        self.directives
            .iter()
            .rev()
            .find(|(offset, _)| *offset < point)
            .is_some_and(|(_, is_off)| *is_off)
    }
}

/// Append the directives in one inter-token gap, tracking byte
/// offsets as the segments reassemble the gap exactly.
fn collect_gap(gap: &str, gap_start: usize, directives: &mut Vec<(usize, bool)>) {
    let Ok(segments) = split_gap(gap) else {
        return;
    };
    let mut offset = gap_start;
    for segment in &segments {
        if let Some(is_off) = directive(segment) {
            directives.push((offset, is_off));
        }
        offset += segment_len(segment);
    }
}

/// `Some(true)` for `@linter:off`, `Some(false)` for
/// `@linter:on`, `None` for any other segment. Delimiters are
/// stripped and the remainder trimmed before the equality test,
/// mirroring Royale's `substring(2, len - …).trim()` comparison.
fn directive(segment: &Segment) -> Option<bool> {
    let inner = match segment {
        Segment::LineComment(text) => text.strip_prefix("//")?,
        Segment::BlockComment(text) => text.strip_prefix("/*")?.strip_suffix("*/")?,
        Segment::Whitespace(_) | Segment::Other(_) => return None,
    };
    // Java's `String.trim()` removes chars `<= ' '`, not the
    // Unicode whitespace set Rust's `trim()` uses.
    match inner.trim_matches(|c: char| c <= ' ') {
        TAG_OFF => Some(true),
        TAG_ON => Some(false),
        _ => None,
    }
}

fn segment_len(segment: &Segment) -> usize {
    match segment {
        Segment::Whitespace(text)
        | Segment::LineComment(text)
        | Segment::BlockComment(text)
        | Segment::Other(text) => text.len(),
    }
}
