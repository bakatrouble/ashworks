//! Expression printing. Parentheses come from `Paren` nodes;
//! every other shape prints flat in infix/prefix form, so the
//! parser's precedence rebuilds the same tree on reparse.
//! Binary chains group by precedence level and break before
//! their operators; call/array/object lists break per item
//! through the document fill.

use ash_asc_parser::ast::{
    AssignOp, BinOp, Expr, ExprKind, ObjectKey, Qualified, Selector, SelectorKind, UnOp,
};
use ash_doc_ir::Doc;

use super::Printer;
use super::edges::{first_char, last_char};
use super::text;

impl Printer<'_> {
    pub(crate) fn expr_doc(&self, expr: &Expr) -> Doc {
        let leading = if let ExprKind::Function(def) = &expr.kind {
            self.leading_inline(&[expr.id, def.id])
        } else {
            self.leading_inline(&[expr.id])
        };
        Doc::concat([leading, self.expr_inner(expr)])
    }

    fn xml_expr(&self, root: &ash_ast::xml::XmlDoc<Box<Expr>>, is_list: bool) -> Doc {
        crate::xml::print_doc(root, is_list, &|hole| self.expr_doc(hole))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression kind; exhaustive printer"
    )]
    fn expr_inner(&self, expr: &Expr) -> Doc {
        match &expr.kind {
            ExprKind::Null => Doc::text("null"),
            ExprKind::Bool(value) => Doc::text(if *value { "true" } else { "false" }),
            ExprKind::Number(raw) => Doc::text(if raw.is_empty() { "0" } else { raw.as_str() }),
            ExprKind::Str(value) => Doc::text(text::quoted(value)),
            ExprKind::Regex { pattern, flags } => Doc::text(format!("/{pattern}/{flags}")),
            ExprKind::Xml { root, is_list } => self.xml_expr(root, *is_list),
            ExprKind::Vector { ty, items } => Doc::concat([
                Doc::text("new <"),
                self.type_doc(ty),
                Doc::text(">"),
                self.paren_list("[", "]", items.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Coerce { expr: inner, .. } => self.expr_doc(inner),
            ExprKind::Iterator(iterator) => self.expr_doc(&iterator.object),
            ExprKind::Error(message) => Doc::text(if message.is_empty() {
                "null".to_string()
            } else {
                message.clone()
            }),
            ExprKind::Undefined => Doc::text("undefined"),
            ExprKind::NaN | ExprKind::DecimalNaN => Doc::text("NaN"),
            ExprKind::Decimal(raw) | ExprKind::RawText(raw) | ExprKind::Placeholder(raw) => {
                Doc::text(raw.clone())
            }
            ExprKind::PseudoCall { name, args } => Doc::concat([
                Doc::text(name.clone()),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::Array(items) => {
                self.paren_list("[", "]", items.iter().map(|e| self.expr_doc(e)).collect())
            }
            ExprKind::Object(fields) => self.paren_list(
                "{",
                "}",
                fields
                    .iter()
                    .map(|(key, value)| {
                        Doc::concat([
                            self.object_key_doc(key),
                            Doc::text(": "),
                            self.expr_doc(value),
                        ])
                    })
                    .collect(),
            ),
            ExprKind::Function(def) => self.fn_doc(def),
            ExprKind::Ident(name) => Doc::text(name.as_str()),
            ExprKind::This => Doc::text("this"),
            ExprKind::Super => Doc::text("super"),
            ExprKind::Member { base, selector } => {
                Doc::concat([self.expr_doc(base), self.selector_doc(selector)])
            }
            ExprKind::Qualified(qualified) => self.qualified_doc(qualified),
            ExprKind::Call { callee, args } => Doc::concat([
                self.expr_doc(callee),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::New { callee, args } => Doc::concat([
                Doc::text("new "),
                self.expr_doc(callee),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::Assign { op, target, value } => self.assign_doc(*op, target, value),
            ExprKind::Binary { .. } => self.binary_chain_doc(expr),
            ExprKind::Unary { op, operand } => self.unary_doc(*op, operand),
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => Doc::group(Doc::indent(Doc::concat([
                self.expr_doc(cond),
                Doc::line(),
                Doc::text("? "),
                self.expr_doc(then_branch),
                Doc::line(),
                Doc::text(": "),
                self.expr_doc(else_branch),
            ]))),
            ExprKind::Paren(items) => {
                if items.len() == 1 {
                    Doc::concat([Doc::text("("), self.expr_doc(&items[0]), Doc::text(")")])
                } else {
                    self.paren_list("(", ")", items.iter().map(|e| self.expr_doc(e)).collect())
                }
            }
            ExprKind::Delete(inner) => Doc::concat([Doc::text("delete "), self.expr_doc(inner)]),
            ExprKind::Void(inner) => Doc::concat([Doc::text("void "), self.expr_doc(inner)]),
            ExprKind::As { value, ty } => {
                Doc::concat([self.expr_doc(value), Doc::text(" as "), self.type_doc(ty)])
            }
            ExprKind::Is { value, ty } => {
                Doc::concat([self.expr_doc(value), Doc::text(" is "), self.type_doc(ty)])
            }
            ExprKind::InstanceOf { value, ty } => Doc::concat([
                self.expr_doc(value),
                Doc::text(" instanceof "),
                self.type_doc(ty),
            ]),
        }
    }

    fn object_key_doc(&self, key: &ObjectKey) -> Doc {
        match key {
            ObjectKey::Ident(name) => Doc::text(name.as_str()),
            ObjectKey::Str(value) => Doc::text(text::quoted(value)),
            ObjectKey::Num(raw) => Doc::text(if raw.is_empty() { "0" } else { raw.as_str() }),
            ObjectKey::Computed {
                expr,
                parenthesized,
            } => {
                if *parenthesized {
                    Doc::concat([Doc::text("("), self.expr_doc(expr), Doc::text(")")])
                } else {
                    self.expr_doc(expr)
                }
            }
        }
    }

    /// `(a, b)` / `[a, b]` / `{k: v}`: flat when it fits, broken
    /// one item per line (fill) when it does not.
    pub(crate) fn paren_list(&self, open: &str, close: &str, items: Vec<Doc>) -> Doc {
        if items.is_empty() {
            return Doc::text(format!("{open}{close}"));
        }
        Doc::group(Doc::concat([
            Doc::text(open),
            Doc::indent(Doc::concat([
                Doc::soft_line(),
                Doc::fill(self.options.comma_doc(), items),
            ])),
            Doc::soft_line(),
            Doc::text(close),
        ]))
    }

    fn selector_doc(&self, selector: &Selector) -> Doc {
        self.selector_payload(&selector.kind, true)
    }

    fn selector_payload(&self, kind: &SelectorKind, dotted: bool) -> Doc {
        let dot = if dotted { "." } else { "" };
        match kind {
            SelectorKind::Name(name) => Doc::text(format!("{dot}{name}")),
            SelectorKind::Computed(expr) => {
                Doc::concat([Doc::text("["), self.expr_doc(expr), Doc::text("]")])
            }
            SelectorKind::Qualified(qualified) => {
                Doc::concat([Doc::text(dot), self.qualified_doc(qualified)])
            }
            SelectorKind::Descendants(inner) => {
                Doc::concat([Doc::text(".."), self.selector_payload(inner, false)])
            }
            SelectorKind::NullCond(inner) => {
                Doc::concat([Doc::text("?."), self.selector_payload(inner, false)])
            }
            SelectorKind::Filter(exprs) => Doc::concat([
                Doc::text(dot),
                self.paren_list("(", ")", exprs.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            SelectorKind::ApplyType(args) => Doc::concat([
                Doc::text(format!("{dot}<")),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    args.iter().map(|ty| self.type_doc(ty)),
                ),
                Doc::text(">"),
            ]),
        }
    }

    fn qualified_doc(&self, qualified: &Qualified) -> Doc {
        let mut parts: Vec<Doc> = Vec::new();
        if qualified.is_attr {
            parts.push(Doc::text("@"));
        }
        if let Some(qualifier) = &qualified.qualifier {
            parts.push(self.expr_doc(qualifier));
            parts.push(Doc::text("::"));
        }
        if let Some(name) = qualified.name {
            parts.push(Doc::text(name.as_str()));
        } else if let Some(computed) = &qualified.computed {
            parts.push(Doc::concat([
                Doc::text("["),
                self.expr_doc(computed),
                Doc::text("]"),
            ]));
        } else {
            parts.push(Doc::text("*"));
        }
        Doc::concat(parts)
    }

    fn assign_doc(&self, op: AssignOp, target: &Expr, value: &Expr) -> Doc {
        let op_text = assign_op_text(op);
        let spaced = self.options.insert_space_binary_operators;
        let before = if spaced || text::merges(last_char(target), op_text.chars().next()) {
            " "
        } else {
            ""
        };
        let after = if spaced || text::merges(op_text.chars().last(), first_char(value)) {
            " "
        } else {
            ""
        };
        Doc::concat([
            self.expr_doc(target),
            Doc::text(before),
            Doc::text(op_text),
            Doc::text(after),
            self.expr_doc(value),
        ])
    }

    fn binary_chain_doc(&self, expr: &Expr) -> Doc {
        let ExprKind::Binary { op, .. } = &expr.kind else {
            return Doc::empty();
        };
        let level = precedence(*op);
        let mut chain: Vec<(Option<BinOp>, &Expr)> = Vec::new();
        collect_chain(expr, level, &mut chain);
        let spaced = self.options.insert_space_binary_operators;
        let mut docs: Vec<Doc> = Vec::new();
        let mut previous: &Expr = chain[0].1;
        docs.push(self.expr_doc(previous));
        for &(op, operand) in &chain[1..] {
            let op = op.unwrap_or(BinOp::Add);
            let op_text = binop_text(op);
            let word = op == BinOp::In;
            let before = if word || spaced {
                Doc::line()
            } else if text::merges(last_char(previous), op_text.chars().next()) {
                Doc::text(" ")
            } else {
                Doc::soft_line()
            };
            let after =
                if word || spaced || text::merges(op_text.chars().last(), first_char(operand)) {
                    Doc::text(" ")
                } else {
                    Doc::empty()
                };
            docs.push(before);
            docs.push(Doc::text(op_text));
            docs.push(after);
            docs.push(self.expr_doc(operand));
            previous = operand;
        }
        Doc::group(Doc::indent(Doc::concat(docs)))
    }

    fn unary_doc(&self, op: UnOp, operand: &Expr) -> Doc {
        match op {
            UnOp::Neg => self.signed_doc("-", operand),
            UnOp::Plus => self.signed_doc("+", operand),
            UnOp::Not => Doc::concat([Doc::text("!"), self.expr_doc(operand)]),
            UnOp::BitNot => Doc::concat([Doc::text("~"), self.expr_doc(operand)]),
            UnOp::Typeof => Doc::concat([Doc::text("typeof "), self.expr_doc(operand)]),
            UnOp::PreInc => Doc::concat([Doc::text("++"), self.expr_doc(operand)]),
            UnOp::PreDec => Doc::concat([Doc::text("--"), self.expr_doc(operand)]),
            UnOp::PostInc => Doc::concat([self.expr_doc(operand), Doc::text("++")]),
            UnOp::PostDec => Doc::concat([self.expr_doc(operand), Doc::text("--")]),
        }
    }

    fn signed_doc(&self, sign: &str, operand: &Expr) -> Doc {
        let space = if text::merges(sign.chars().next(), first_char(operand)) {
            " "
        } else {
            ""
        };
        Doc::concat([Doc::text(sign), Doc::text(space), self.expr_doc(operand)])
    }
}

fn collect_chain<'expr>(
    node: &'expr Expr,
    level: u8,
    chain: &mut Vec<(Option<BinOp>, &'expr Expr)>,
) {
    if let ExprKind::Binary {
        op: inner,
        left,
        right,
    } = &node.kind
        && precedence(*inner) == level
    {
        collect_chain(left, level, chain);
        chain.push((Some(*inner), right));
    } else {
        chain.push((None, node));
    }
}

fn precedence(op: BinOp) -> u8 {
    match op {
        BinOp::NullCoalesce => 0,
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::BitOr => 3,
        BinOp::BitXor => 4,
        BinOp::BitAnd => 5,
        BinOp::EqEq | BinOp::EqEqEq | BinOp::BangEq | BinOp::BangEqEq => 6,
        BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq | BinOp::In => 7,
        BinOp::Shl | BinOp::Shr | BinOp::ShrU => 8,
        BinOp::Add | BinOp::Sub => 9,
        BinOp::Mul | BinOp::Div | BinOp::Mod => 10,
    }
}

fn binop_text(op: BinOp) -> &'static str {
    match op {
        BinOp::Or => "||",
        BinOp::And => "&&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::BitAnd => "&",
        BinOp::EqEq => "==",
        BinOp::EqEqEq => "===",
        BinOp::BangEq => "!=",
        BinOp::BangEqEq => "!==",
        BinOp::Lt => "<",
        BinOp::LtEq => "<=",
        BinOp::Gt => ">",
        BinOp::GtEq => ">=",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::ShrU => ">>>",
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::In => "in",
        BinOp::NullCoalesce => "??",
    }
}

fn assign_op_text(op: AssignOp) -> &'static str {
    match op {
        AssignOp::Eq => "=",
        AssignOp::Plus => "+=",
        AssignOp::Minus => "-=",
        AssignOp::Star => "*=",
        AssignOp::Slash => "/=",
        AssignOp::Percent => "%=",
        AssignOp::Amp => "&=",
        AssignOp::Pipe => "|=",
        AssignOp::Caret => "^=",
        AssignOp::Shl => "<<=",
        AssignOp::Shr => ">>=",
        AssignOp::ShrU => ">>>=",
    }
}
