//! NodeId-keyed trivia side table: leading/trailing comments and
//! blank-line counts for numbered nodes, built from recorded lexer
//! gaps ([`crate::lexer::tokenize_all_with_trivia`]) by span match
//! after [`crate::number_nodes`].
//!
//! The AST itself stays trivia-free (comments never enter node
//! equality or diagnostics); a printer looks trivia up by `NodeId`
//! and a miss means "no trivia" — which is also the whole answer
//! for hand-built trees, whose zero spans never match a gap.
//!
//! Assignment rules per inter-token gap:
//! - comments before the gap's first line terminator are
//!   `trailing` on the innermost statement covering the previous
//!   token (same-line comments belong to the line they follow);
//! - later comments are `leading` on the outermost numbered node
//!   starting at the next token (falling back to the first node
//!   starting after it, then the program root);
//! - `blank_lines_before` counts gap line terminators past the
//!   first (the previous line's own terminator), i.e. empty lines
//!   between the previous token and this node.

use std::collections::HashMap;

use crate::ast::{
    Case, Catch, ClassDef, Expr, FunctionDef, Import, InterfaceDef, InterfaceMember, Package,
    Param, Program, Stmt, UNNUMBERED_NODE, VarBinding, VarDef,
};
use crate::lexer::{Gap, Segment, Token, tokenize_all_with_trivia};
use crate::parser::{ParseError, parse_all};
use crate::visit::Visit;
use ash_ids::NodeId;

/// Comment shape in the side table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentKind {
    /// `// …` (text includes the `//` prefix, no terminator).
    Line,
    /// `/* … */` including both delimiters, possibly multi-line.
    Block,
}

/// One comment attached to a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriviaComment {
    pub kind: CommentKind,
    /// Verbatim comment text as written.
    pub text: String,
}

/// Trivia attached to one numbered node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeTrivia {
    /// Comments on their own lines before the node, in source order.
    pub leading: Vec<TriviaComment>,
    /// Same-line comments after the node's last token, in order.
    pub trailing: Vec<TriviaComment>,
    /// Empty lines between the previous token and this node
    /// (line terminators in the leading gap past the first).
    pub blank_lines_before: u32,
}

impl NodeTrivia {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.leading.is_empty() && self.trailing.is_empty() && self.blank_lines_before == 0
    }
}

/// `NodeId` → trivia for one numbered program. Unnumbered or
/// spanless nodes (hand-built trees) never appear: lookups miss.
#[derive(Clone, Debug, Default)]
pub struct TriviaTable {
    by_node: HashMap<NodeId, NodeTrivia>,
}

impl TriviaTable {
    /// Trivia for `id`, when any gap attached to that node.
    #[must_use]
    pub fn get(&self, id: NodeId) -> Option<&NodeTrivia> {
        self.by_node.get(&id)
    }

    /// Number of nodes carrying trivia.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_node.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty()
    }
}

/// One numbered node's match span (pre-order index breaks ties:
/// parents visit before children, so the minimum order at any
/// offset is the outermost node starting there).
struct NodeSpan {
    id: NodeId,
    start: usize,
    end: usize,
    order: u32,
    is_stmt: bool,
}

#[derive(Default)]
struct Collector {
    spans: Vec<NodeSpan>,
    next_order: u32,
    program: Option<NodeId>,
}

impl Collector {
    fn push(&mut self, id: NodeId, span: crate::lexer::Span, is_stmt: bool) {
        if id == UNNUMBERED_NODE || span.line == 0 {
            return;
        }
        self.spans.push(NodeSpan {
            id,
            start: span.offset,
            end: span.end(),
            order: self.next_order,
            is_stmt,
        });
        self.next_order += 1;
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_program(&mut self, node: &'ast Program) {
        if node.id != UNNUMBERED_NODE && node.span.line > 0 {
            self.program = Some(node.id);
        }
        self.push(node.id, node.span, false);
        crate::visit::walk_program(self, node);
    }

    fn visit_package(&mut self, node: &'ast Package) {
        self.push(node.id, node.span, false);
        crate::visit::walk_package(self, node);
    }

    fn visit_import(&mut self, node: &'ast Import) {
        self.push(node.id, node.span, false);
        crate::visit::walk_import(self, node);
    }

    fn visit_case(&mut self, node: &'ast Case) {
        self.push(node.id, node.span(), false);
        crate::visit::walk_case(self, node);
    }

    fn visit_catch(&mut self, node: &'ast Catch) {
        self.push(node.id, node.span(), false);
        crate::visit::walk_catch(self, node);
    }

    fn visit_interface_member(&mut self, node: &'ast InterfaceMember) {
        if let InterfaceMember::Method { id, name_span, .. } = node {
            self.push(*id, name_span.unwrap_or_default(), false);
        }
        crate::visit::walk_interface_member(self, node);
    }

    fn visit_stmt(&mut self, node: &'ast Stmt) {
        self.push(node.id, node.span(), true);
        crate::visit::walk_stmt(self, node);
    }

    fn visit_class_def(&mut self, node: &'ast ClassDef) {
        self.push(node.id, node.span, false);
        crate::visit::walk_class_def(self, node);
    }

    fn visit_interface_def(&mut self, node: &'ast InterfaceDef) {
        self.push(node.id, node.span, false);
        crate::visit::walk_interface_def(self, node);
    }

    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        self.push(node.id, node.span, false);
        crate::visit::walk_function_def(self, node);
    }

    fn visit_var_def(&mut self, node: &'ast VarDef) {
        self.push(node.id, node.span, false);
        crate::visit::walk_var_def(self, node);
    }

    fn visit_param(&mut self, node: &'ast Param) {
        self.push(node.id, node.span, false);
        crate::visit::walk_param(self, node);
    }

    fn visit_var_binding(&mut self, node: &'ast VarBinding) {
        self.push(node.id, node.span, false);
        crate::visit::walk_var_binding(self, node);
    }

    fn visit_expr(&mut self, node: &'ast Expr) {
        self.push(node.id, node.span, false);
        crate::visit::walk_expr(self, node);
    }
}

/// Split one gap into (trailing, leading, line-terminator count).
/// Without a previous token every comment is leading.
fn split_gap(gap: &Gap, has_prev: bool) -> (Vec<TriviaComment>, Vec<TriviaComment>, u32) {
    let mut trailing = Vec::new();
    let mut leading = Vec::new();
    let mut newlines = 0_u32;
    let mut on_line = has_prev;
    for seg in &gap.segments {
        match seg {
            Segment::Whitespace(text) => {
                newlines += crate::lexer::gaps::newline_count(text);
                if text.contains(['\n', '\r']) {
                    on_line = false;
                }
            }
            Segment::LineComment(text) => {
                let comment = TriviaComment {
                    kind: CommentKind::Line,
                    text: text.clone(),
                };
                if on_line {
                    trailing.push(comment);
                } else {
                    leading.push(comment);
                }
            }
            Segment::BlockComment(text) => {
                let comment = TriviaComment {
                    kind: CommentKind::Block,
                    text: text.clone(),
                };
                if on_line {
                    trailing.push(comment);
                } else {
                    leading.push(comment);
                }
                if text.contains('\n') {
                    on_line = false;
                }
            }
            Segment::Other(_) => {}
        }
    }
    (trailing, leading, newlines)
}

/// Outermost node starting exactly at `offset` (minimum pre-order).
fn exact_owner(exact: &HashMap<usize, (u32, NodeId)>, offset: usize) -> Option<NodeId> {
    exact.get(&offset).map(|&(_, id)| id)
}

/// Node with the smallest start after `offset` (ties: outermost).
fn above_owner(sorted: &[&NodeSpan], offset: usize) -> Option<NodeId> {
    let idx = sorted.partition_point(|s| s.start <= offset);
    sorted.get(idx).map(|s| s.id)
}

/// Innermost statement covering `prev` (largest end not past the
/// token, ties outermost), else the outermost non-program node
/// containing it, else the program root.
fn trailing_owner(
    stmts_by_end: &[&NodeSpan],
    spans: &[NodeSpan],
    prev: &Token,
    program: Option<NodeId>,
) -> Option<NodeId> {
    let prev_start = prev.span.offset;
    let prev_end = prev.span.end();
    let past = stmts_by_end.partition_point(|s| s.end <= prev_end);
    if past > 0 {
        let best_end = stmts_by_end[past - 1].end;
        if let Some(best) = stmts_by_end[..past]
            .iter()
            .rev()
            .take_while(|s| s.end == best_end)
            .filter(|s| s.start <= prev_start)
            .min_by_key(|s| s.order)
        {
            return Some(best.id);
        }
    }
    spans
        .iter()
        .filter(|s| Some(s.id) != program && s.start <= prev_start && prev_end <= s.end)
        .min_by_key(|s| s.order)
        .map(|s| s.id)
        .or(program)
}

/// Build the trivia table for a numbered `program` from recorded
/// lexer output. `toks`/`gaps` must come from the same source
/// tokenization (`gaps[i]` precedes `toks[i]`); mismatched slices
/// yield an empty table rather than panicking.
#[must_use]
pub fn build_trivia_table(program: &Program, toks: &[Token], gaps: &[Gap]) -> TriviaTable {
    if toks.is_empty() || toks.len() != gaps.len() {
        return TriviaTable::default();
    }
    let mut collector = Collector::default();
    collector.visit_program(program);
    let spans = collector.spans;
    let mut exact: HashMap<usize, (u32, NodeId)> = HashMap::new();
    for span in &spans {
        let entry = exact.entry(span.start).or_insert((span.order, span.id));
        if span.order < entry.0 {
            *entry = (span.order, span.id);
        }
    }
    let mut sorted: Vec<&NodeSpan> = spans.iter().collect();
    sorted.sort_by_key(|s| (s.start, s.order));
    let mut stmts_by_end: Vec<&NodeSpan> = spans.iter().filter(|s| s.is_stmt).collect();
    stmts_by_end.sort_by_key(|s| (s.end, s.order));

    let mut table = TriviaTable::default();
    for (i, (tok, gap)) in toks.iter().zip(gaps).enumerate() {
        let (trailing, leading, newlines) = split_gap(gap, i > 0);
        if !leading.is_empty() || newlines > 0 {
            let owner = exact_owner(&exact, tok.span.offset)
                .or_else(|| above_owner(&sorted, tok.span.offset))
                .or(collector.program);
            if let Some(id) = owner {
                let blanks = if i == 0 {
                    newlines
                } else {
                    newlines.saturating_sub(1)
                };
                let entry = table.by_node.entry(id).or_default();
                entry.leading.extend(leading);
                entry.blank_lines_before = entry.blank_lines_before.max(blanks);
            }
        }
        if !trailing.is_empty()
            && i > 0
            && let Some(id) = trailing_owner(&stmts_by_end, &spans, &toks[i - 1], collector.program)
        {
            table
                .by_node
                .entry(id)
                .or_default()
                .trailing
                .extend(trailing);
        }
    }
    table
}

/// Parse a whole unit collecting every diagnostic, with its trivia
/// table (see [`build_trivia_table`]). Tokenizes twice (once for
/// the parse, once recording gaps): this opt-in path keeps the
/// compiler's hot parse path free of recording overhead.
pub fn parse_all_with_trivia(src: &str) -> Result<(Program, TriviaTable), Vec<ParseError>> {
    let (toks, gaps, _lex_errors) = tokenize_all_with_trivia(src);
    let program = parse_all(src)?;
    let table = build_trivia_table(&program, &toks, &gaps);
    Ok((program, table))
}

/// Single-diagnostic form of [`parse_all_with_trivia`] (mirrors
/// [`crate::parser::parse`]).
pub fn parse_with_trivia(src: &str) -> Result<(Program, TriviaTable), ParseError> {
    parse_all_with_trivia(src).map_err(|mut errors| {
        if errors.is_empty() {
            ParseError {
                offset: 0,
                line: 1,
                column: 1,
                message: "Syntax error.".to_string(),
                code: crate::diag::AscCode::Uncoded,
            }
        } else {
            errors.remove(0)
        }
    })
}
