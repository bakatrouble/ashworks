//! Trivia re-attachment: leading comments and blank lines go on
//! their own lines at line-start positions, trailing comments
//! stay at the end of their statement line, and comments attached
//! to mid-line nodes (expression operands, parameters) are
//! spliced inline — block comments space-separated, line comments
//! forced onto their own lines. Blank lines only make sense at
//! line starts, so inline positions drop them. Node ids that miss
//! the table (synthesized trees) contribute nothing.

use ash_asc_parser::ast::Stmt;
use ash_asc_parser::ast::StmtKind;
use ash_asc_parser::trivia::{CommentKind, TriviaComment};
use ash_doc_ir::Doc;
use ash_ids::NodeId;

use super::Printer;
use super::text;

/// Leading comments and blank-line count merged over several node
/// ids (a statement and its definition node share one line start;
/// the table assigns a gap to exactly one of them, so merging is
/// just union in id order with the max blank count).
#[derive(Default)]
pub(crate) struct MergedTrivia {
    pub blanks: u32,
    pub leading: Vec<TriviaComment>,
    pub trailing: Vec<TriviaComment>,
}

impl Printer<'_> {
    pub(crate) fn merged_trivia(&self, ids: &[NodeId]) -> MergedTrivia {
        let mut merged = MergedTrivia::default();
        if let Some(table) = self.trivia {
            for id in ids {
                if let Some(node) = table.get(*id) {
                    merged.blanks = merged.blanks.max(node.blank_lines_before);
                    merged.leading.extend(node.leading.iter().cloned());
                    merged.trailing.extend(node.trailing.iter().cloned());
                }
            }
        }
        merged
    }

    /// Node ids whose trivia belongs to a statement's line: the
    /// statement itself plus its definition/import node.
    pub(crate) fn stmt_trivia_ids(stmt: &Stmt) -> Vec<NodeId> {
        let mut ids = vec![stmt.id];
        match &stmt.kind {
            StmtKind::Var(def) => ids.push(def.id),
            StmtKind::Function(def) => ids.push(def.id),
            StmtKind::Class(def) => ids.push(def.id),
            StmtKind::Interface(def) => ids.push(def.id),
            StmtKind::Import(import) => ids.push(import.id),
            _ => {}
        }
        ids
    }

    fn capped_blanks(&self, merged: &MergedTrivia) -> u32 {
        // The table's blank count includes the line terminator of
        // every leading comment line; subtract those so the
        // emitted blank lines reparse to the same count.
        let blanks = merged
            .blanks
            .saturating_sub(u32::try_from(merged.leading.len()).unwrap_or(u32::MAX));
        blanks.min(u32::try_from(self.options.max_preserve_new_lines).unwrap_or(u32::MAX))
    }

    /// Blank lines (capped) then leading comments, one per line —
    /// the lines a statement list emits before a statement.
    pub(crate) fn leading_lines(&self, ids: &[NodeId]) -> Vec<Doc> {
        let merged = self.merged_trivia(ids);
        let mut lines = Vec::new();
        for _ in 0..self.capped_blanks(&merged) {
            lines.push(Doc::empty());
        }
        for comment in &merged.leading {
            lines.push(Doc::text(self.comment_text(comment)));
        }
        lines
    }

    /// Trailing comments for the end of a statement line.
    pub(crate) fn trailing_comments(&self, ids: &[NodeId]) -> Vec<TriviaComment> {
        self.merged_trivia(ids).trailing
    }

    /// Inline prefix for a mid-line node: block comments inline,
    /// line comments on forced lines of their own.
    pub(crate) fn leading_inline(&self, ids: &[NodeId]) -> Doc {
        let merged = self.merged_trivia(ids);
        let mut parts: Vec<Doc> = Vec::new();
        for comment in &merged.leading {
            match comment.kind {
                CommentKind::Block => {
                    // A same-line block comment re-parses as
                    // trailing trivia on the enclosing statement;
                    // the break keeps it leading on this node.
                    parts.push(Doc::hardline());
                    parts.push(Doc::text(comment.text.clone()));
                }
                CommentKind::Line => {
                    parts.push(Doc::hardline());
                    parts.push(Doc::text(self.comment_text(comment)));
                    parts.push(Doc::hardline());
                }
            }
        }
        Doc::concat(parts)
    }

    pub(crate) fn comment_text(&self, comment: &TriviaComment) -> String {
        match comment.kind {
            CommentKind::Line => {
                text::line_comment(&comment.text, self.options.insert_space_line_comment)
            }
            CommentKind::Block => comment.text.clone(),
        }
    }

    /// Statement-kind comment text (`StmtKind::Comment` carries
    /// the full `//` text).
    pub(crate) fn stmt_comment_text(&self, comment: &str) -> String {
        text::line_comment(comment, self.options.insert_space_line_comment)
    }
}
