//! Trivia re-attachment over the AS2 side table. The AS2 table
//! assigns one lexer gap to every node whose span starts at (or
//! ends after) the gap's following token, so the same segments
//! appear under many node ids; the printer deduplicates segments
//! within one lookup and claims each segment once per document
//! build (see `Printer::claim`).
//!
//! Emission positions are chosen so captured comments
//! recapture on reparse under either table construction (with
//! or without `Newline` tokens in the stream): a block comment
//! printed on its own line is followed by a newline token, which
//! moves it to the pre-newline gap in an unfiltered stream, so
//! block comments ride inline on the line they lead (and
//! trailing comments ride inline at list ends). Line comments
//! survive on their own lines either way (the lexer eats their
//! terminating newline). Trailing comments are emitted only at
//! the end of a statement list — elsewhere the next statement's
//! leading gap is the same gap and carries them. Mid-line nodes
//! splice comments inline (`leading_inline`).

use std::collections::HashSet;

use ash_as2::ast::{NodeId, Statement, TriviaKind, TriviaSegment};
use ash_doc_ir::Doc;

use super::Printer;
use super::text;

/// Leading trivia of a line-start node: blank/comment lines to
/// emit before it, plus block comments to prefix onto its line.
#[derive(Default)]
pub(crate) struct LeadingLines {
    pub lines: Vec<Doc>,
    pub inline_blocks: Vec<String>,
}

/// Leading/trailing segments merged over several node ids
/// (deduplicated by segment span: same-gap copies share spans).
#[derive(Default)]
pub(crate) struct MergedTrivia {
    pub leading: Vec<TriviaSegment>,
    pub trailing: Vec<TriviaSegment>,
}

impl Printer<'_> {
    pub(crate) fn merged_trivia(&self, ids: &[NodeId]) -> MergedTrivia {
        let mut merged = MergedTrivia::default();
        let Some(table) = self.trivia_table() else {
            return merged;
        };
        let mut seen_lead: HashSet<(usize, usize)> = HashSet::new();
        let mut seen_trail: HashSet<(usize, usize)> = HashSet::new();
        for id in ids {
            if let Some(node) = table.get(*id) {
                for segment in &node.leading {
                    if seen_lead.insert((segment.span.start, segment.span.end)) {
                        merged.leading.push(segment.clone());
                    }
                }
                for segment in &node.trailing {
                    if seen_trail.insert((segment.span.start, segment.span.end)) {
                        merged.trailing.push(segment.clone());
                    }
                }
            }
        }
        merged
    }

    /// Node id whose trivia belongs to a statement's line start.
    pub(crate) fn stmt_trivia_ids(stmt: &Statement) -> Vec<NodeId> {
        vec![stmt.id]
    }

    /// Blank lines before a node, derived from its leading gap:
    /// whitespace newlines, minus the break that ends the
    /// previous line — except a gap starting at offset 0 (file
    /// start), where only whitespace before the first comment
    /// counts. Line-comment
    /// terminators are not whitespace segments, so comments on
    /// their own lines never inflate the count. Capped by
    /// `max_preserve_new_lines`.
    fn leading_blanks(&self, leading: &[TriviaSegment]) -> usize {
        let at_file_start = leading
            .first()
            .is_some_and(|segment| segment.span.start == 0);
        let blanks = if at_file_start {
            // No previous line to end: only whitespace before
            // the first comment is blank lines (whitespace after
            // a leading comment block is not moved above it).
            leading
                .iter()
                .take_while(|segment| segment.kind == TriviaKind::Whitespace)
                .map(TriviaSegment::newline_count)
                .sum()
        } else {
            let newlines: usize = leading
                .iter()
                .filter(|segment| segment.kind == TriviaKind::Whitespace)
                .map(TriviaSegment::newline_count)
                .sum();
            newlines.saturating_sub(1)
        };
        blanks.min(self.options.max_preserve_new_lines)
    }

    /// Blank lines (capped) and line comments, one per line,
    /// plus the block comments that prefix the node's own line.
    /// Claims the gap's segments so nested same-start nodes do
    /// not re-emit them inline.
    pub(crate) fn leading_lines(&self, ids: &[NodeId]) -> LeadingLines {
        let merged = self.merged_trivia(ids);
        for segment in &merged.leading {
            self.claim(segment);
        }
        let mut out = LeadingLines {
            lines: Vec::new(),
            inline_blocks: Vec::new(),
        };
        for _ in 0..self.leading_blanks(&merged.leading) {
            out.lines.push(Doc::empty());
        }
        for segment in &merged.leading {
            match segment.kind {
                TriviaKind::LineComment => {
                    out.lines.push(Doc::text(self.comment_text(segment)));
                }
                TriviaKind::BlockComment => {
                    out.inline_blocks.push(segment.text.clone());
                }
                TriviaKind::Whitespace => {}
            }
        }
        out
    }

    /// Trailing comments for the end of a statement line; only
    /// called for the last statement of a list, where no following
    /// statement's leading gap would carry the same comments.
    /// All comments ride inline: an own-line block would land in
    /// the pre-newline gap on reparse and vanish.
    pub(crate) fn trailing_comments(&self, ids: &[NodeId]) -> Vec<String> {
        let merged = self.merged_trivia(ids);
        for segment in &merged.trailing {
            self.claim(segment);
        }
        merged
            .trailing
            .iter()
            .filter(|segment| segment.kind != TriviaKind::Whitespace)
            .map(|segment| self.comment_text(segment))
            .collect()
    }

    /// Inline prefix document for block comments collected by
    /// [`leading_lines`](Printer::leading_lines): each block
    /// followed by one space, directly before the node's text.
    pub(crate) fn block_prefix(blocks: &[String]) -> Doc {
        let mut parts = Vec::new();
        for block in blocks {
            parts.push(Doc::text(block.clone()));
            parts.push(Doc::text(" "));
        }
        Doc::concat(parts)
    }

    /// Inline prefix for a mid-line node whose leading gap has
    /// not been claimed yet: block comments inline (forced onto
    /// a fresh line first — a same-line block would reparse as
    /// trailing trivia of the enclosing statement), line
    /// comments on forced lines of their own.
    pub(crate) fn leading_inline(&self, ids: &[NodeId]) -> Doc {
        let merged = self.merged_trivia(ids);
        let mut parts: Vec<Doc> = Vec::new();
        for segment in &merged.leading {
            if segment.kind == TriviaKind::Whitespace || self.is_claimed(segment) {
                continue;
            }
            self.claim(segment);
            match segment.kind {
                TriviaKind::BlockComment => {
                    parts.push(Doc::hardline());
                    parts.push(Doc::text(segment.text.clone()));
                }
                TriviaKind::LineComment => {
                    parts.push(Doc::hardline());
                    parts.push(Doc::text(self.comment_text(segment)));
                    parts.push(Doc::hardline());
                }
                TriviaKind::Whitespace => {}
            }
        }
        Doc::concat(parts)
    }

    pub(crate) fn comment_text(&self, segment: &TriviaSegment) -> String {
        match segment.kind {
            TriviaKind::LineComment => {
                // Segment text carries its terminating newline;
                // the printed line break supplies it instead.
                let text = segment
                    .text
                    .strip_suffix("\r\n")
                    .or_else(|| segment.text.strip_suffix(['\n', '\r']))
                    .unwrap_or(&segment.text);
                text::line_comment(text, self.options.insert_space_line_comment)
            }
            TriviaKind::BlockComment | TriviaKind::Whitespace => segment.text.clone(),
        }
    }
}
