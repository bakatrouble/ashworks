//! Block layout: braces and clause separators, switch and
//! try/catch/finally assembly.

use ash_asc_parser::ast::{Case, Catch, Expr, Stmt, StmtKind};
use ash_doc_ir::Doc;

use crate::Printer;

impl Printer<'_> {
    pub(crate) fn control_body(&self, header: Doc, body: &Stmt) -> Doc {
        if let StmtKind::Block(stmts) = &body.kind {
            self.braced(header, self.stmt_lines(stmts), true)
        } else {
            Doc::concat([header, Doc::text(" "), self.branch_doc(body)])
        }
    }

    pub(crate) fn clause_separator(&self) -> Doc {
        if self.options.insert_new_line_else {
            Doc::hardline()
        } else {
            Doc::text(" ")
        }
    }

    /// A braced body: `header { lines }` with the configured brace
    /// style and empty-block collapsing. `lines` are logical lines
    /// already carrying their trivia; empty means no content.
    pub(crate) fn braced(&self, header: Doc, lines: Vec<Doc>, indent_contents: bool) -> Doc {
        let empty_header = header.is_empty();
        let open = |printer: &Printer<'_>| -> Doc {
            if printer.options.open_brace_new_line {
                Doc::concat([Doc::hardline(), Doc::text("{")])
            } else if empty_header {
                Doc::text("{")
            } else {
                Doc::text(" {")
            }
        };
        if lines.is_empty() {
            if self.options.collapse_empty_blocks {
                let braces = if self.options.open_brace_new_line && !empty_header {
                    Doc::concat([Doc::hardline(), Doc::text("{}")])
                } else if empty_header {
                    Doc::text("{}")
                } else {
                    Doc::text(" {}")
                };
                return Doc::concat([header, braces]);
            }
            return Doc::concat([header, open(self), Doc::hardline(), Doc::text("}")]);
        }
        let joined = Doc::join(&Doc::hardline(), lines);
        let inner = if indent_contents {
            Doc::indent(Doc::concat([Doc::hardline(), joined]))
        } else {
            Doc::concat([Doc::hardline(), joined])
        };
        Doc::concat([header, open(self), inner, Doc::hardline(), Doc::text("}")])
    }

    pub(crate) fn switch_doc(&self, scrutinee: &Expr, cases: &[Case]) -> Doc {
        let header = self.control_header("switch", scrutinee);
        if cases.is_empty() {
            return self.braced(header, Vec::new(), true);
        }
        let mut docs: Vec<Doc> = Vec::new();
        for (index, case) in cases.iter().enumerate() {
            if index > 0 {
                docs.push(Doc::hardline());
            }
            for line in self.leading_lines(&[case.id]) {
                docs.push(line);
                docs.push(Doc::hardline());
            }
            let mut label = match &case.value {
                Some(value) => {
                    Doc::concat([Doc::text("case "), self.expr_doc(value), Doc::text(":")])
                }
                None => Doc::text("default:"),
            };
            for comment in self.trailing_comments(&[case.id]) {
                label = Doc::concat([
                    label,
                    Doc::text(" "),
                    Doc::text(self.comment_text(&comment)),
                ]);
            }
            docs.push(label);
            let body_lines = self.stmt_lines(&case.body);
            if !body_lines.is_empty() {
                let joined = Doc::join(&Doc::hardline(), body_lines);
                if self.options.indent_switch_contents {
                    docs.push(Doc::indent(Doc::concat([Doc::hardline(), joined])));
                } else {
                    docs.push(Doc::hardline());
                    docs.push(joined);
                }
            }
        }
        self.braced(header, vec![Doc::concat(docs)], true)
    }

    pub(crate) fn try_doc(&self, body: &Stmt, catches: &[Catch], finally: Option<&Stmt>) -> Doc {
        let mut doc = self.control_body(Doc::text("try"), body);
        for catch in catches {
            let header = Doc::concat([
                self.leading_inline(&[catch.id]),
                Doc::text("catch"),
                Doc::text(self.options.flow_space()),
                Doc::text("("),
                self.param_doc(&catch.param),
                Doc::text(")"),
            ]);
            let clause = self.control_body(header, &catch.body);
            doc = Doc::concat([doc, self.clause_separator(), clause]);
        }
        if let Some(finally) = finally {
            let clause = self.control_body(Doc::text("finally"), finally);
            doc = Doc::concat([doc, self.clause_separator(), clause]);
        }
        doc
    }
}
