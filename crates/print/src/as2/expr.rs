//! Expression printing. Parentheses come from `Parenthesis`
//! nodes; every other shape prints flat in infix/prefix form, so
//! the parser's precedence rotation rebuilds the same tree on
//! reparse (parsed trees never carry a binary/unary operand the
//! rotation would re-associate differently — those shapes exist
//! only hand-built). Binary chains group by the parser's
//! precedence level and break before their operators; call,
//! array, and object lists break per item through the fill.

use ash_as2::ast::{Affix, BinaryOperator, ConstantKind, Expr, ExprKind, ObjectKey, UnaryOperator};
use ash_doc_ir::Doc;

use super::Printer;
use super::edges::{dot_field_name, first_char, last_char};
use super::text;

impl Printer<'_> {
    pub(crate) fn expr_doc(&self, expr: &Expr) -> Doc {
        Doc::concat([self.leading_inline(&[expr.id]), self.expr_inner(expr)])
    }

    fn expr_inner(&self, expr: &Expr) -> Doc {
        match &expr.value {
            ExprKind::Constant(kind) => Self::constant_doc(kind),
            ExprKind::Call { name, args } => Doc::concat([
                self.expr_doc(name),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::New { name, args } => Doc::concat([
                Doc::text("new "),
                self.expr_doc(name),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::BinaryOperator(..) => self.binary_chain_doc(expr),
            ExprKind::UnaryOperator(op, operand) => self.unary_doc(*op, operand),
            ExprKind::Parenthesis(inner) => {
                Doc::concat([Doc::text("("), self.expr_doc(inner), Doc::text(")")])
            }
            ExprKind::Ternary { condition, yes, no } => Doc::group(Doc::indent(Doc::concat([
                self.expr_doc(condition),
                Doc::line(),
                Doc::text("? "),
                self.expr_doc(yes),
                Doc::line(),
                Doc::text(": "),
                self.expr_doc(no),
            ]))),
            ExprKind::InitObject(fields) => self.paren_list(
                "{",
                "}",
                fields
                    .iter()
                    .map(|(key, value)| {
                        let key_doc = match key {
                            ObjectKey::Name(name) => Doc::text(name.clone()),
                            ObjectKey::Computed(key_expr) => Doc::concat([
                                Doc::text("("),
                                self.expr_doc(key_expr),
                                Doc::text(")"),
                            ]),
                        };
                        Doc::concat([key_doc, Doc::text(": "), self.expr_doc(value)])
                    })
                    .collect(),
            ),
            ExprKind::InitArray(items) => {
                self.paren_list("[", "]", items.iter().map(|e| self.expr_doc(e)).collect())
            }
            ExprKind::Field(object, field) => self.field_doc(object, field),
            ExprKind::NullConditional { base, name } => match dot_field_name(name) {
                Some(field) => Doc::concat([self.expr_doc(base), Doc::text(format!("?.{field}"))]),
                None => Doc::concat([
                    self.expr_doc(base),
                    Doc::text("?.["),
                    self.expr_doc(name),
                    Doc::text("]"),
                ]),
            },
            ExprKind::ApplyType { object, params } => Doc::concat([
                self.expr_doc(object),
                Doc::text(".<"),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    params.iter().map(|p| self.expr_doc(p)),
                ),
                Doc::text(">"),
            ]),
            ExprKind::Descendants { object, name } => {
                Doc::concat([self.expr_doc(object), Doc::text(".."), self.expr_doc(name)])
            }
            ExprKind::Filter { object, predicate } => Doc::concat([
                self.expr_doc(object),
                Doc::text(".("),
                self.expr_doc(predicate),
                Doc::text(")"),
            ]),
            ExprKind::TypeOf(inner) => Doc::concat([Doc::text("typeof "), self.expr_doc(inner)]),
            ExprKind::Delete(inner) => Doc::concat([Doc::text("delete "), self.expr_doc(inner)]),
            ExprKind::Void(inner) => Doc::concat([Doc::text("void "), self.expr_doc(inner)]),
            ExprKind::Function(function) => self.function_doc(function, true),
            ExprKind::GetVariable(inner) => {
                Doc::concat([Doc::text("get("), self.expr_doc(inner), Doc::text(")")])
            }
            ExprKind::SetVariable(name, value) => Doc::concat([
                Doc::text("set"),
                self.paren_list("(", ")", vec![self.expr_doc(name), self.expr_doc(value)]),
            ]),
            ExprKind::PseudoCall { name, args } => Doc::concat([
                Doc::text(name.clone()),
                self.paren_list("(", ")", args.iter().map(|e| self.expr_doc(e)).collect()),
            ]),
            ExprKind::Comma(items) => {
                if items.is_empty() {
                    Doc::empty()
                } else {
                    self.paren_list("(", ")", items.iter().map(|e| self.expr_doc(e)).collect())
                }
            }
            ExprKind::Declare(decl) => self.var_doc(std::slice::from_ref(decl.as_ref())),
            ExprKind::RawText(raw) | ExprKind::Placeholder(raw) => Doc::text(raw.clone()),
        }
    }

    fn constant_doc(kind: &ConstantKind) -> Doc {
        match kind {
            ConstantKind::String(value) => Doc::text(text::quoted(value)),
            ConstantKind::Identifier(name) => Doc::text(name.clone()),
            ConstantKind::Integer(lit) => {
                if lit.raw.is_empty() {
                    Doc::text(lit.value.to_string())
                } else {
                    Doc::text(lit.raw.clone())
                }
            }
            ConstantKind::Float(lit) => {
                if lit.raw.is_empty() {
                    Doc::text(format!("{:?}", lit.value))
                } else {
                    Doc::text(lit.raw.clone())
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

    fn field_doc(&self, object: &Expr, field: &Expr) -> Doc {
        if let Some(name) = dot_field_name(field) {
            // A numeric literal base needs the space (`5 .x`):
            // `5.x` would lex as the float `5.` plus `x`.
            let space = if matches!(object.value, ExprKind::Constant(ConstantKind::Integer(_)))
                || matches!(object.value, ExprKind::Constant(ConstantKind::Float(_)))
            {
                " "
            } else {
                ""
            };
            return Doc::concat([self.expr_doc(object), Doc::text(format!("{space}.{name}"))]);
        }
        Doc::concat([
            self.expr_doc(object),
            Doc::text("["),
            self.expr_doc(field),
            Doc::text("]"),
        ])
    }

    fn binary_chain_doc(&self, expr: &Expr) -> Doc {
        let ExprKind::BinaryOperator(op, ..) = &expr.value else {
            return Doc::empty();
        };
        let level = precedence(*op);
        let mut chain: Vec<(Option<BinaryOperator>, &Expr)> = Vec::new();
        collect_chain(expr, level, &mut chain);
        let spaced = self.options.insert_space_binary_operators;
        let mut docs: Vec<Doc> = Vec::new();
        let mut previous: &Expr = chain[0].1;
        docs.push(self.expr_doc(previous));
        for &(op, operand) in &chain[1..] {
            let op = op.unwrap_or(BinaryOperator::Add);
            let op_text = operator_text(op);
            let word = op.keyword_text().is_some();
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

    fn unary_doc(&self, op: UnaryOperator, operand: &Expr) -> Doc {
        match op {
            UnaryOperator::Sub => self.signed_doc("-", operand),
            UnaryOperator::Add => self.signed_doc("+", operand),
            UnaryOperator::BitNot => Doc::concat([Doc::text("~"), self.expr_doc(operand)]),
            UnaryOperator::LogicalNot => Doc::concat([Doc::text("!"), self.expr_doc(operand)]),
            UnaryOperator::Increment(Affix::Prefix) => {
                Doc::concat([Doc::text("++"), self.expr_doc(operand)])
            }
            UnaryOperator::Decrement(Affix::Prefix) => {
                Doc::concat([Doc::text("--"), self.expr_doc(operand)])
            }
            UnaryOperator::Increment(Affix::Postfix) => {
                Doc::concat([self.expr_doc(operand), Doc::text("++")])
            }
            UnaryOperator::Decrement(Affix::Postfix) => {
                Doc::concat([self.expr_doc(operand), Doc::text("--")])
            }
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
    chain: &mut Vec<(Option<BinaryOperator>, &'expr Expr)>,
) {
    if let ExprKind::BinaryOperator(inner, left, right) = &node.value
        && precedence(*inner) == level
    {
        collect_chain(left, level, chain);
        chain.push((Some(*inner), right));
    } else {
        chain.push((None, node));
    }
}

/// Precedence levels mirroring the parser's rotation groups
/// (higher binds tighter; only equality of level matters for
/// chain collection). Assignment ops share the lowest level:
/// the parser keeps them right-nested, and the flat spelling
/// reparses right-nested because the left spine is what the
/// chain collects.
fn precedence(op: BinaryOperator) -> u8 {
    match op {
        BinaryOperator::Assign
        | BinaryOperator::AddAssign
        | BinaryOperator::SubAssign
        | BinaryOperator::DivideAssign
        | BinaryOperator::MultiplyAssign
        | BinaryOperator::ModuloAssign
        | BinaryOperator::BitAndAssign
        | BinaryOperator::BitOrAssign
        | BinaryOperator::BitXorAssign
        | BinaryOperator::BitShiftLeftAssign
        | BinaryOperator::BitShiftRightAssign
        | BinaryOperator::BitShiftRightUnsignedAssign => 0,
        BinaryOperator::NullCoalesce => 1,
        BinaryOperator::LogicalOr
        | BinaryOperator::LogicalAnd
        | BinaryOperator::BooleanAnd
        | BinaryOperator::BooleanOr => 2,
        BinaryOperator::BitAnd | BinaryOperator::BitOr | BinaryOperator::BitXor => 3,
        BinaryOperator::Equal
        | BinaryOperator::StrictEqual
        | BinaryOperator::NotEqual
        | BinaryOperator::StrictNotEqual
        | BinaryOperator::StringEqual
        | BinaryOperator::StringNotEqual => 4,
        BinaryOperator::LessThan
        | BinaryOperator::LessThanEqual
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterThanEqual
        | BinaryOperator::StringLessThan
        | BinaryOperator::StringGreaterThan
        | BinaryOperator::StringGreaterThanEqual
        | BinaryOperator::StringLessThanEqual
        | BinaryOperator::InstanceOf
        | BinaryOperator::In
        | BinaryOperator::As
        | BinaryOperator::Is => 5,
        BinaryOperator::BitShiftLeft
        | BinaryOperator::BitShiftRight
        | BinaryOperator::BitShiftRightUnsigned => 6,
        BinaryOperator::Add | BinaryOperator::Sub | BinaryOperator::StringAdd => 7,
        BinaryOperator::Multiply | BinaryOperator::Divide | BinaryOperator::Modulo => 8,
    }
}

fn operator_text(op: BinaryOperator) -> &'static str {
    if let Some(keyword) = op.keyword_text() {
        return keyword;
    }
    match op {
        BinaryOperator::Add => "+",
        BinaryOperator::Assign => "=",
        BinaryOperator::AddAssign => "+=",
        BinaryOperator::Sub => "-",
        BinaryOperator::SubAssign => "-=",
        BinaryOperator::Divide => "/",
        BinaryOperator::DivideAssign => "/=",
        BinaryOperator::Multiply => "*",
        BinaryOperator::MultiplyAssign => "*=",
        BinaryOperator::Modulo => "%",
        BinaryOperator::ModuloAssign => "%=",
        BinaryOperator::BitAnd => "&",
        BinaryOperator::BitAndAssign => "&=",
        BinaryOperator::BitOr => "|",
        BinaryOperator::BitOrAssign => "|=",
        BinaryOperator::BitXor => "^",
        BinaryOperator::BitXorAssign => "^=",
        BinaryOperator::BitShiftLeft => "<<",
        BinaryOperator::BitShiftLeftAssign => "<<=",
        BinaryOperator::BitShiftRight => ">>",
        BinaryOperator::BitShiftRightAssign => ">>=",
        BinaryOperator::BitShiftRightUnsigned => ">>>",
        BinaryOperator::BitShiftRightUnsignedAssign => ">>>=",
        BinaryOperator::Equal => "==",
        BinaryOperator::StrictEqual => "===",
        BinaryOperator::NotEqual => "!=",
        BinaryOperator::StrictNotEqual => "!==",
        BinaryOperator::LessThan => "<",
        BinaryOperator::LessThanEqual => "<=",
        BinaryOperator::GreaterThan => ">",
        BinaryOperator::GreaterThanEqual => ">=",
        BinaryOperator::LogicalAnd => "&&",
        BinaryOperator::LogicalOr => "||",
        BinaryOperator::NullCoalesce => "??",
        // Word operators handled by `keyword_text` above.
        BinaryOperator::In
        | BinaryOperator::As
        | BinaryOperator::Is
        | BinaryOperator::InstanceOf
        | BinaryOperator::StringEqual
        | BinaryOperator::StringGreaterThan
        | BinaryOperator::StringGreaterThanEqual
        | BinaryOperator::StringLessThan
        | BinaryOperator::StringLessThanEqual
        | BinaryOperator::StringNotEqual
        | BinaryOperator::BooleanAnd
        | BinaryOperator::BooleanOr
        | BinaryOperator::StringAdd => "",
    }
}
