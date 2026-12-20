//! Expression arm of the validate walker (split from `mod.rs`
//! for the line cap; inherent entry so the `Visit` impl in the
//! parent module stays one delegate).

use std::collections::HashMap;

use ash_asc_parser::ast::{Expr, ExprKind, TypeRef};
use ash_asc_parser::visit::Visit as _;

use super::super::tables::simple_name;
use super::Walker;

impl Walker<'_, '_> {
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "exhaustive AST mirror: one arm per expression shape"
    )]
    pub(super) fn expr_entry(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::Undefined
            | ExprKind::NaN
            | ExprKind::DecimalNaN
            | ExprKind::Decimal(_)
            | ExprKind::RawText(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Ident(_)
            | ExprKind::Qualified(_) => {}
            ExprKind::PseudoCall { args, .. } => {
                for a in args {
                    self.visit_expr(a);
                }
            }
            ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let ash_asc_parser::ast::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Paren(items) => {
                for i in items {
                    self.visit_expr(i);
                }
            }
            ExprKind::Box(x)
            | ExprKind::ToObject(x)
            | ExprKind::Coerce { expr: x, .. }
            | ExprKind::Delete(x)
            | ExprKind::Void(x)
            | ExprKind::Unary { operand: x, .. } => self.visit_expr(x),
            ExprKind::Iterator(it) => {
                self.visit_expr(&it.object);
                self.visit_expr(&it.index);
            }
            ExprKind::Array(items) => {
                self.checks.arrays.push(e.span);
                for i in items {
                    self.visit_expr(i);
                }
            }
            ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            ExprKind::Function(f) => {
                self.locals_stack.push(HashMap::new());
                for p in &f.sig.params {
                    let ty =
                        p.ty.as_ref()
                            .map_or_else(|| "*".to_string(), TypeRef::qualified);
                    self.declare(&p.name, ty);
                }
                if let Some(body) = &f.body {
                    for s in body {
                        self.visit_stmt(s);
                    }
                }
                self.locals_stack.pop();
            }
            ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                self.walk_selector(selector);
                self.check_access(base, selector);
            }
            ExprKind::Call { callee, args } => {
                self.expr_callee(callee);
                for a in args {
                    self.visit_expr(a);
                }
                if self.with_depth == 0 {
                    self.check_call(callee, args);
                }
            }
            ExprKind::New { callee, args } => {
                // `new I()` where `I` is a known interface (and no class
                // shares the name): reference `kError_InterfacesCannotBeInstantiated`.
                if let ExprKind::Ident(name) = &callee.kind {
                    let simple = simple_name(name);
                    let is_class = self.checks.tables.classes.iter().any(|c| c.name == simple);
                    let is_iface = self
                        .checks
                        .tables
                        .interfaces
                        .iter()
                        .any(|i| i.name == simple);
                    if is_iface && !is_class {
                        self.checks.push(
                            callee.span,
                            "Interfaces cannot be instantiated with the new operator.".to_string(),
                            self.out,
                        );
                    }
                }
                self.visit_expr(callee);
                for a in args {
                    self.visit_expr(a);
                }
            }
            ExprKind::Assign { target, value, .. } => {
                // The target member keeps its own access check via `Member`.
                if !matches!(target.kind, ExprKind::Member { .. }) {
                    self.visit_expr(target);
                } else if let ExprKind::Member { base, selector } = &target.kind {
                    self.visit_expr(base);
                    self.walk_selector(selector);
                    self.check_access(base, selector);
                }
                self.visit_expr(value);
            }
            ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            ExprKind::As { value, .. }
            | ExprKind::Is { value, .. }
            | ExprKind::InstanceOf { value, .. } => {
                self.visit_expr(value);
            }
        }
    }
}
