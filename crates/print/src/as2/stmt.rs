//! Statement printing: blocks and branch bodies, control flow,
//! for headers, directives, and statement lists with trivia
//! lines. `tail_semi` threads the one context where a trailing
//! `;` cannot be printed: a `do` body is followed by its
//! `while` keyword, which the parser matches without consuming
//! a preceding semicolon.

use ash_as2::ast::{Expr, ExprKind, ForCondition, Statement, StatementKind};
use ash_doc_ir::Doc;

use super::Printer;
use super::text;

impl Printer<'_> {
    /// Lines for a statement list: per statement its blank-line
    /// and comment lines, then the statement line. Trailing
    /// comments are emitted only after the last statement —
    /// elsewhere the next statement's leading gap is the same
    /// gap and carries them.
    pub(crate) fn stmt_lines(&self, stmts: &[Statement]) -> Vec<Doc> {
        let mut lines: Vec<Doc> = Vec::new();
        let last = stmts.len().saturating_sub(1);
        for (index, stmt) in stmts.iter().enumerate() {
            let ids = Self::stmt_trivia_ids(stmt);
            let leading = self.leading_lines(&ids);
            lines.extend(leading.lines);
            let mut line = Doc::concat([
                Self::block_prefix(&leading.inline_blocks),
                self.stmt_inner_doc(stmt),
            ]);
            if index == last {
                for comment in self.trailing_comments(&ids) {
                    line = Doc::concat([line, Doc::text(" "), Doc::text(comment)]);
                }
            }
            if line.is_empty() {
                continue;
            }
            lines.push(line);
        }
        lines
    }

    /// Statement body in branch position (after `if (…)`, `else`,
    /// a label, …): leading trivia spliced inline before it.
    fn branch_doc(&self, stmt: &Statement, tail_semi: bool) -> Doc {
        let ids = Self::stmt_trivia_ids(stmt);
        Doc::concat([
            self.leading_inline(&ids),
            self.stmt_inner_maybe(stmt, tail_semi),
        ])
    }

    pub(crate) fn stmt_inner_doc(&self, stmt: &Statement) -> Doc {
        self.stmt_inner_maybe(stmt, true)
    }

    fn stmt_inner_maybe(&self, stmt: &Statement, tail_semi: bool) -> Doc {
        match &stmt.value {
            StatementKind::If { .. }
            | StatementKind::While { .. }
            | StatementKind::DoWhile { .. }
            | StatementKind::With { .. }
            | StatementKind::TellTarget { .. }
            | StatementKind::WaitForFrame { .. }
            | StatementKind::TimelineHandler { .. }
            | StatementKind::ForIn { .. } => self.flow_doc(stmt, tail_semi),
            StatementKind::Block(stmts) => self.braced(Doc::empty(), self.stmt_lines(stmts), true),
            StatementKind::Declare(decls) => Self::with_semi(self.var_doc(decls), tail_semi),
            StatementKind::Return(values) => Self::with_semi(self.return_doc(values), tail_semi),
            StatementKind::Throw(values) => Self::with_semi(self.throw_doc(values), tail_semi),
            StatementKind::Expr(expr) => {
                // A function-literal statement is the AS2
                // named-function declaration shape; like other
                // brace-terminated declarations it takes no `;`.
                if matches!(expr.value, ExprKind::Function(_)) {
                    self.expr_doc(expr)
                } else {
                    Self::with_semi(self.expr_doc(expr), tail_semi)
                }
            }
            StatementKind::Break(label) | StatementKind::Continue(label) => {
                let keyword = if matches!(stmt.value, StatementKind::Break(_)) {
                    "break"
                } else {
                    "continue"
                };
                let mut doc = Doc::text(keyword);
                if let Some(label) = label {
                    doc = Doc::concat([doc, Doc::text(format!(" {label}"))]);
                }
                Self::with_semi(doc, tail_semi)
            }
            StatementKind::Import(import) => Self::with_semi(Self::import_doc(import), tail_semi),
            StatementKind::Include(path) => {
                // `#include` takes no terminator: the newline
                // separator (or a following `while`/`else`, whose
                // matchers skip newlines) closes the statement.
                Doc::concat([Doc::text("#include "), Doc::text(text::quoted(path))])
            }
            StatementKind::Try(try_catch) => self.try_doc(try_catch),
            StatementKind::Switch { target, elements } => self.switch_doc(target, elements),
            StatementKind::Interface {
                name,
                extends,
                body,
            } => self.interface_doc(name, extends.as_ref(), body),
            StatementKind::Class {
                name,
                extends,
                implements,
                members,
            } => self.class_doc(false, name, extends.as_ref(), implements, members),
            StatementKind::IntrinsicClass {
                name,
                extends,
                implements,
                members,
            } => self.class_doc(true, name, extends.as_ref(), implements, members),
            StatementKind::InlinePCode(lines) => Doc::text(format!(
                "@PCode {{{}}}",
                lines
                    .iter()
                    .map(pcode_line_text)
                    .collect::<Vec<_>>()
                    .join("\n")
            )),
            StatementKind::Error => {
                if tail_semi {
                    Doc::text(";")
                } else {
                    Doc::empty()
                }
            }
            StatementKind::Labeled { label, body } => Doc::concat([
                Doc::text(format!("{label}: ")),
                self.branch_doc(body, tail_semi),
            ]),
            StatementKind::StrictMode => Self::with_semi(Doc::text("#strict"), tail_semi),
            StatementKind::Comment(comment) => {
                if !tail_semi || comment.trim_end().ends_with(';') {
                    Doc::text(comment.clone())
                } else {
                    Doc::concat([Doc::text(comment.clone()), Doc::text(";")])
                }
            }
            StatementKind::RawText(raw) | StatementKind::Placeholder(raw) => {
                if !tail_semi || raw.trim_end().ends_with(';') {
                    Doc::text(raw.clone())
                } else {
                    Doc::concat([Doc::text(raw.clone()), Doc::text(";")])
                }
            }
        }
    }

    fn flow_doc(&self, stmt: &Statement, tail_semi: bool) -> Doc {
        match &stmt.value {
            StatementKind::If { condition, yes, no } => {
                let header = self.control_header("if", condition);
                let mut doc = self.branch_or_block(header, yes, tail_semi && no.is_none());
                if let Some(other) = no {
                    let clause = self.branch_or_block(Doc::text("else"), other, tail_semi);
                    doc = Doc::concat([doc, self.clause_separator(), clause]);
                }
                doc
            }
            StatementKind::While { condition, body } => {
                let header = self.control_header("while", condition);
                self.branch_or_block(header, body, tail_semi)
            }
            StatementKind::DoWhile { condition, body } => {
                // The body never carries the statement-final `;`:
                // the parser expects `while` right after it.
                let mut doc = self.branch_or_block(Doc::text("do"), body, false);
                doc = Doc::concat([
                    doc,
                    Doc::text(" while"),
                    Doc::text(self.options.flow_space()),
                    Doc::text("("),
                    self.expr_doc(condition),
                    Doc::text(")"),
                ]);
                Self::with_semi(doc, tail_semi)
            }
            StatementKind::With { target, body } => {
                let header = self.control_header("with", target);
                self.branch_or_block(header, body, tail_semi)
            }
            StatementKind::TellTarget { target, body } => {
                let header = self.control_header("tellTarget", target);
                self.branch_or_block(header, body, tail_semi)
            }
            StatementKind::WaitForFrame {
                frame,
                scene,
                if_loaded,
            } => {
                let args = match scene {
                    Some(scene) => vec![self.expr_doc(scene), self.expr_doc(frame)],
                    None => vec![self.expr_doc(frame)],
                };
                let header = Doc::concat([
                    Doc::text("ifFrameLoaded"),
                    Doc::text(self.options.flow_space()),
                    self.paren_list("(", ")", args),
                ]);
                self.branch_or_block(header, if_loaded, tail_semi)
            }
            StatementKind::TimelineHandler {
                clip_event,
                event,
                body,
            } => {
                let keyword = if *clip_event { "onClipEvent" } else { "on" };
                let header = Doc::concat([
                    Doc::text(keyword),
                    Doc::text(self.options.flow_space()),
                    Doc::text("("),
                    Doc::text(event.value.clone()),
                    Doc::text(")"),
                ]);
                self.branch_or_block(header, body, tail_semi)
            }
            StatementKind::ForIn { condition, body } => {
                let header = self.for_header(condition);
                self.branch_or_block(header, body, tail_semi)
            }
            _ => Doc::empty(),
        }
    }

    fn with_semi(doc: Doc, tail_semi: bool) -> Doc {
        if tail_semi {
            Doc::concat([doc, Doc::text(";")])
        } else {
            doc
        }
    }

    /// Branch body after a header: braced when the body is a
    /// block, else the statement spliced after one space.
    fn branch_or_block(&self, header: Doc, body: &Statement, tail_semi: bool) -> Doc {
        if let StatementKind::Block(stmts) = &body.value {
            self.braced(header, self.stmt_lines(stmts), true)
        } else {
            Doc::concat([header, Doc::text(" "), self.branch_doc(body, tail_semi)])
        }
    }

    fn for_header(&self, condition: &ForCondition) -> Doc {
        let head = Doc::concat([
            Doc::text("for"),
            Doc::text(self.options.flow_space()),
            Doc::text("("),
        ]);
        match condition {
            ForCondition::Enumerate {
                variable,
                declare,
                object,
            } => Doc::concat([
                head,
                Doc::text(if *declare { "var " } else { "" }),
                Doc::text(variable.clone()),
                Doc::text(" in "),
                self.expr_doc(object),
                Doc::text(")"),
            ]),
            ForCondition::Classic {
                initialize,
                condition,
                update,
            } => {
                let semi_space = if self.options.insert_space_for_loop_semicolon {
                    " "
                } else {
                    ""
                };
                let mut header = head;
                if let Some(init) = initialize {
                    header = Doc::concat([header, self.for_init_doc(init)]);
                }
                header = Doc::concat([header, Doc::text(";")]);
                if !condition.is_empty() {
                    header = Doc::concat([
                        header,
                        Doc::text(semi_space),
                        Doc::join(
                            &Doc::text(self.options.comma_text()),
                            condition.iter().map(|e| self.expr_doc(e)),
                        ),
                    ]);
                }
                header = Doc::concat([header, Doc::text(";")]);
                if !update.is_empty() {
                    header = Doc::concat([
                        header,
                        Doc::text(semi_space),
                        Doc::join(
                            &Doc::text(self.options.comma_text()),
                            update.iter().map(|e| self.expr_doc(e)),
                        ),
                    ]);
                }
                Doc::concat([header, Doc::text(")")])
            }
        }
    }

    fn for_init_doc(&self, init: &Statement) -> Doc {
        match &init.value {
            StatementKind::Declare(decls) => self.var_doc(decls),
            StatementKind::Expr(expr) => self.expr_doc(expr),
            // The parser builds only the two shapes above; any
            // other hand-built init prints best-effort without a
            // terminator.
            _ => self.stmt_inner_maybe(init, false),
        }
    }

    /// `return` values: the parser reads a parenthesized list
    /// first, so multiple values print parenthesized, and a
    /// single `Parenthesis` value prints double-parenthesized
    /// (one layer is the list, the other the node's own).
    fn return_doc(&self, values: &[Expr]) -> Doc {
        match values {
            [] => Doc::text("return"),
            [single] if is_parenthesis(single) => {
                Doc::concat([Doc::text("return ("), self.expr_doc(single), Doc::text(")")])
            }
            [single] => Doc::concat([Doc::text("return "), self.expr_doc(single)]),
            many => Doc::concat([
                Doc::text("return "),
                self.paren_list("(", ")", many.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
        }
    }

    /// `throw` values: the parser reads a bare comma list (or a
    /// parenthesized one), so values print bare — except a single
    /// `Parenthesis` value, which prints double-parenthesized.
    fn throw_doc(&self, values: &[Expr]) -> Doc {
        match values {
            [] => Doc::text("throw"),
            [single] if is_parenthesis(single) => {
                Doc::concat([Doc::text("throw ("), self.expr_doc(single), Doc::text(")")])
            }
            _ => Doc::concat([
                Doc::text("throw "),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    values.iter().map(|e| self.expr_doc(e)),
                ),
            ]),
        }
    }
}

/// One structured pcode listing line as printed text.
fn pcode_line_text(line: &genco_lang_avmasm::Line) -> String {
    match line {
        genco_lang_avmasm::Line::Instruction(item) => item.render(),
        genco_lang_avmasm::Line::Label(label) => label.render().to_string(),
        genco_lang_avmasm::Line::Comment(comment) => format!(";{}", comment.0),
        genco_lang_avmasm::Line::Keyword(keyword) => keyword.render(),
        genco_lang_avmasm::Line::Try(try_item) => try_item.render(),
        genco_lang_avmasm::Line::ConstantPool(pool) => pool.render(),
        genco_lang_avmasm::Line::Block(block) => format!(
            "{} {{\n{}\n}}",
            block.header.render(),
            block
                .lines
                .iter()
                .map(pcode_line_text)
                .collect::<Vec<_>>()
                .join("\n")
        ),
        header_line => genco_lang_avmasm::FormatOptions::default()
            .format(&header_line.tokens())
            .unwrap_or_default()
            .trim_end_matches('\n')
            .to_string(),
    }
}

fn is_parenthesis(expr: &Expr) -> bool {
    matches!(expr.value, ExprKind::Parenthesis(_))
}
