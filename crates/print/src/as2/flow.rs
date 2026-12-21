//! Block layout: braces and clause separators, switch and
//! try/catch/finally assembly.

use ash_as2::ast::{Catch, Expr, SwitchElement, TryCatch};
use ash_doc_ir::Doc;

use super::Printer;

impl Printer<'_> {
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

    pub(crate) fn clause_separator(&self) -> Doc {
        if self.options.insert_new_line_else {
            Doc::hardline()
        } else {
            Doc::text(" ")
        }
    }

    /// `keyword (expr)` control-flow header.
    pub(crate) fn control_header(&self, keyword: &str, expr: &Expr) -> Doc {
        Doc::concat([
            Doc::text(keyword),
            Doc::text(self.options.flow_space()),
            Doc::text("("),
            self.expr_doc(expr),
            Doc::text(")"),
        ])
    }

    pub(crate) fn switch_doc(&self, target: &Expr, elements: &[SwitchElement]) -> Doc {
        let header = self.control_header("switch", target);
        if elements.is_empty() {
            return self.braced(header, Vec::new(), true);
        }
        let mut docs: Vec<Doc> = Vec::new();
        let mut started = false;
        for element in elements {
            match element {
                SwitchElement::Case(value) => {
                    if started {
                        docs.push(Doc::hardline());
                    }
                    started = true;
                    let leading = self.leading_lines(&[value.id]);
                    for line in leading.lines {
                        docs.push(line);
                        docs.push(Doc::hardline());
                    }
                    // The case expression's captured gap ends at
                    // the expression token, so its block comments
                    // prefix the expression, after `case `.
                    docs.push(Doc::concat([
                        Doc::text("case "),
                        Self::block_prefix(&leading.inline_blocks),
                        self.expr_doc(value),
                        Doc::text(":"),
                    ]));
                }
                SwitchElement::Default => {
                    if started {
                        docs.push(Doc::hardline());
                    }
                    started = true;
                    docs.push(Doc::text("default:"));
                }
                SwitchElement::Statement(stmt) => {
                    let body_lines = self.stmt_lines(std::slice::from_ref(stmt));
                    if !body_lines.is_empty() {
                        let joined = Doc::join(&Doc::hardline(), body_lines);
                        if self.options.indent_switch_contents && started {
                            docs.push(Doc::indent(Doc::concat([Doc::hardline(), joined])));
                        } else if started {
                            docs.push(Doc::concat([Doc::hardline(), joined]));
                        } else {
                            docs.push(joined);
                        }
                        started = true;
                    }
                }
            }
        }
        self.braced(header, vec![Doc::concat(docs)], true)
    }

    pub(crate) fn try_doc(&self, try_catch: &TryCatch) -> Doc {
        let mut doc = self.braced(Doc::text("try"), self.stmt_lines(&try_catch.try_body), true);
        for (ty, catch) in &try_catch.typed_catches {
            let header = self.catch_header(Some(ty.value.as_str()), catch);
            let clause = self.braced(header, self.stmt_lines(&catch.body), true);
            doc = Doc::concat([doc, self.clause_separator(), clause]);
        }
        if let Some(catch) = &try_catch.catch_all {
            let header = self.catch_header(None, catch);
            let clause = self.braced(header, self.stmt_lines(&catch.body), true);
            doc = Doc::concat([doc, self.clause_separator(), clause]);
        }
        // An empty finally vec is the parser's "no finally"
        // shape, so an empty finally block is not re-emitted.
        if !try_catch.finally.is_empty() {
            let clause = self.braced(
                Doc::text("finally"),
                self.stmt_lines(&try_catch.finally),
                true,
            );
            doc = Doc::concat([doc, self.clause_separator(), clause]);
        }
        doc
    }

    fn catch_header(&self, ty: Option<&str>, catch: &Catch) -> Doc {
        let mut header = Doc::concat([
            Doc::text("catch"),
            Doc::text(self.options.flow_space()),
            Doc::text("("),
            Doc::text(catch.name.value.clone()),
        ]);
        if let Some(ty) = ty {
            header = Doc::concat([
                header,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                Doc::text(ty),
            ]);
        }
        Doc::concat([header, Doc::text(")")])
    }
}
