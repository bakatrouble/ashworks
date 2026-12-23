//! Statement printing: blocks and brace style, control flow,
//! switch/try assembly, and statement lists with trivia lines.

use ash_asc_parser::ast::{Expr, ForInBinding, ForInit, PragmaArg, Stmt, StmtKind};
use ash_doc_ir::Doc;

use super::Printer;
use super::text;

impl Printer<'_> {
    /// Lines for a statement list: per statement its blank-line
    /// and comment lines, then the statement line with any
    /// trailing comments. Empty-rendering statements (binary
    /// definitions) contribute only their trivia lines.
    pub(crate) fn stmt_lines(&self, stmts: &[Stmt]) -> Vec<Doc> {
        let mut lines: Vec<Doc> = Vec::new();
        for stmt in stmts {
            let ids = Self::stmt_trivia_ids(stmt);
            lines.extend(self.leading_lines(&ids));
            let mut line = self.stmt_inner_doc(stmt);
            let trailing = self.trailing_comments(&ids);
            if line.is_empty() && trailing.is_empty() {
                continue;
            }
            for comment in &trailing {
                line = Doc::concat([line, Doc::text(" "), Doc::text(self.comment_text(comment))]);
            }
            lines.push(line);
        }
        lines
    }

    /// Statement body in branch position (after `if (…)`, `else`,
    /// a label, …): leading trivia spliced inline before it.
    pub(crate) fn branch_doc(&self, stmt: &Stmt) -> Doc {
        let ids = Self::stmt_trivia_ids(stmt);
        Doc::concat([self.leading_inline(&ids), self.stmt_inner_doc(stmt)])
    }

    pub(crate) fn stmt_inner_doc(&self, stmt: &Stmt) -> Doc {
        match &stmt.kind {
            StmtKind::If { .. }
            | StmtKind::While { .. }
            | StmtKind::DoWhile { .. }
            | StmtKind::With { .. } => self.flow_doc(stmt),
            StmtKind::For { .. } | StmtKind::ForIn { .. } => self.for_doc(stmt),
            StmtKind::Import(_)
            | StmtKind::Include(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::SuperCall { .. }
            | StmtKind::DefaultXmlNamespace(_)
            | StmtKind::NamespaceDef { .. }
            | StmtKind::UsePragma(_) => self.directive_doc(stmt),
            StmtKind::Block(stmts) => self.braced(Doc::empty(), self.stmt_lines(stmts), true),
            StmtKind::Empty => Doc::text(";"),
            StmtKind::Expr(expr) => Doc::concat([self.expr_doc(expr), Doc::text(";")]),
            StmtKind::Var(def) => Doc::concat([self.var_doc(def, true), Doc::text(";")]),
            StmtKind::Function(def) => {
                let doc = self.fn_doc(def);
                if def.body.is_none() {
                    Doc::concat([doc, Doc::text(";")])
                } else {
                    doc
                }
            }
            StmtKind::Class(def) => self.class_doc(def),
            StmtKind::Interface(def) => self.interface_doc(def),
            StmtKind::Switch { scrutinee, cases } => self.switch_doc(scrutinee, cases),
            StmtKind::Try {
                body,
                catches,
                finally,
            } => self.try_doc(body, catches, finally.as_deref()),
            StmtKind::Return { expr, .. } => {
                let mut doc = Doc::text("return");
                if let Some(expr) = expr {
                    doc = Doc::concat([doc, Doc::text(" "), self.expr_doc(expr)]);
                }
                Doc::concat([doc, Doc::text(";")])
            }
            StmtKind::Break { label, .. } => Self::break_doc("break", *label),
            StmtKind::Continue { label, .. } => Self::break_doc("continue", *label),
            StmtKind::Throw(expr) => {
                Doc::concat([Doc::text("throw "), self.expr_doc(expr), Doc::text(";")])
            }
            StmtKind::Labeled { label, body } => {
                Doc::concat([Doc::text(format!("{label}: ")), self.branch_doc(body)])
            }
            StmtKind::BinaryDef(_) => Doc::empty(),
            StmtKind::Error(message) => {
                if message.is_empty() {
                    Doc::text(";")
                } else if message.trim_end().ends_with(';') {
                    Doc::text(message.clone())
                } else {
                    Doc::concat([Doc::text(message.clone()), Doc::text(";")])
                }
            }
            StmtKind::RawText(raw) | StmtKind::Placeholder(raw) => {
                if raw.trim_end().ends_with(';') {
                    Doc::text(raw.clone())
                } else {
                    Doc::concat([Doc::text(raw.clone()), Doc::text(";")])
                }
            }
            StmtKind::Comment(comment) => Doc::text(self.stmt_comment_text(comment)),
        }
    }

    fn flow_doc(&self, stmt: &Stmt) -> Doc {
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let header = self.control_header("if", cond);
                let mut doc = self.control_body(header, then_branch);
                if let Some(other) = else_branch {
                    let clause = self.control_body(Doc::text("else"), other);
                    doc = Doc::concat([doc, self.clause_separator(), clause]);
                }
                doc
            }
            StmtKind::While { cond, body } => {
                let header = self.control_header("while", cond);
                self.control_body(header, body)
            }
            StmtKind::DoWhile { body, cond } => {
                let head = Doc::text("do");
                let mut doc = self.control_body(head, body);
                doc = Doc::concat([
                    doc,
                    Doc::text(" while"),
                    Doc::text(self.options.flow_space()),
                    Doc::text("("),
                    self.expr_doc(cond),
                    Doc::text(");"),
                ]);
                doc
            }
            StmtKind::With { target, body } => {
                let header = self.control_header("with", target);
                self.control_body(header, body)
            }
            _ => Doc::empty(),
        }
    }

    fn for_doc(&self, stmt: &Stmt) -> Doc {
        match &stmt.kind {
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                let semi_space = if self.options.insert_space_for_loop_semicolon {
                    " "
                } else {
                    ""
                };
                let mut header = Doc::concat([
                    Doc::text("for"),
                    Doc::text(self.options.flow_space()),
                    Doc::text("("),
                ]);
                if let Some(init) = init {
                    let init_doc = match init {
                        ForInit::Var(def) => self.var_doc(def, false),
                        ForInit::Expr(expr) => self.expr_doc(expr),
                    };
                    header = Doc::concat([header, init_doc]);
                }
                header = Doc::concat([header, Doc::text(";")]);
                if let Some(cond) = cond {
                    header = Doc::concat([header, Doc::text(semi_space), self.expr_doc(cond)]);
                }
                header = Doc::concat([header, Doc::text(";")]);
                if let Some(step) = step {
                    header = Doc::concat([header, Doc::text(semi_space), self.expr_doc(step)]);
                }
                header = Doc::concat([header, Doc::text(")")]);
                self.control_body(header, body)
            }
            StmtKind::ForIn {
                each,
                binding,
                target,
                body,
            } => {
                let mut header =
                    Doc::concat([Doc::text("for"), Doc::text(self.options.flow_space())]);
                if *each {
                    header = Doc::concat([
                        header,
                        Doc::text("each"),
                        Doc::text(self.options.flow_space()),
                    ]);
                }
                let binding_doc = match binding {
                    ForInBinding::Var(def) => self.var_doc(def, false),
                    ForInBinding::Expr(expr) => self.expr_doc(expr),
                };
                header = Doc::concat([
                    header,
                    Doc::text("("),
                    binding_doc,
                    Doc::text(" in "),
                    self.expr_doc(target),
                    Doc::text(")"),
                ]);
                self.control_body(header, body)
            }
            _ => Doc::empty(),
        }
    }

    fn directive_doc(&self, stmt: &Stmt) -> Doc {
        match &stmt.kind {
            StmtKind::Import(import) => Doc::concat([Self::import_doc(import), Doc::text(";")]),
            StmtKind::Include(path) => Doc::concat([
                Doc::text("include "),
                Doc::text(text::quoted(path)),
                Doc::text(";"),
            ]),
            StmtKind::UseNamespace { name, .. } => {
                Doc::concat([Doc::text(format!("use namespace {name};"))])
            }
            StmtKind::SuperCall { args, .. } => Doc::concat([
                Doc::text("super"),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
                Doc::text(";"),
            ]),
            StmtKind::DefaultXmlNamespace(expr) => Doc::concat([
                Doc::text("default xml namespace = "),
                self.expr_doc(expr),
                Doc::text(";"),
            ]),
            StmtKind::NamespaceDef {
                attrs,
                metadata,
                name,
                value,
                is_config,
                ..
            } => Doc::concat([
                self.namespace_def_doc(attrs, metadata, *name, value.as_ref(), *is_config),
                Doc::text(";"),
            ]),
            StmtKind::UsePragma(items) => {
                let docs: Vec<Doc> = items
                    .iter()
                    .map(|item| {
                        let mut doc = Doc::text(item.name.as_str());
                        if let Some(arg) = &item.arg {
                            let arg_text = match arg {
                                PragmaArg::Bool(value) => {
                                    if *value { "true" } else { "false" }.to_string()
                                }
                                PragmaArg::Number(raw) => raw.clone(),
                                PragmaArg::Str(value) => text::quoted(value),
                                PragmaArg::Ident(name) => name.to_string(),
                            };
                            doc = Doc::concat([doc, Doc::text(" "), Doc::text(arg_text)]);
                        }
                        doc
                    })
                    .collect();
                Doc::concat([
                    Doc::text("use "),
                    Doc::join(&Doc::text(self.options.comma_text()), docs),
                    Doc::text(";"),
                ])
            }
            _ => Doc::empty(),
        }
    }

    fn break_doc(keyword: &str, label: Option<ash_ids::Symbol>) -> Doc {
        let mut doc = Doc::text(keyword);
        if let Some(label) = label {
            doc = Doc::concat([doc, Doc::text(format!(" {label}"))]);
        }
        Doc::concat([doc, Doc::text(";")])
    }

    pub(crate) fn control_header(&self, keyword: &str, cond: &Expr) -> Doc {
        Doc::concat([
            Doc::text(keyword),
            Doc::text(self.options.flow_space()),
            Doc::text("("),
            self.expr_doc(cond),
            Doc::text(")"),
        ])
    }
}
