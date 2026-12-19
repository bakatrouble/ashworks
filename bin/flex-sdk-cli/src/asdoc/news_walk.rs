//! `NewsWalker`: the `Visit` implementation behind
//! `news::walk_expr` (split out of `news` for the 400-line
//! layout cap; see that module's docs for the semantics).

use asc_frontend::ast::{Expr, ExprKind};
use asc_frontend::visit::Visit;

use crate::asdoc::news::{ExprScope, cast_call_warning, classify_new_callee};
use crate::asdoc::rootref::root_ref;
use crate::asdoc::surface::{NewCtx, Surface};

/// Expression walker state (FLEX-306 port onto
/// `asc_frontend::visit::Visit`; the free functions above
/// and below keep the caller-facing shape). Child dispatch
/// goes through `visit_expr`; arms whose shape the generic
/// walk would enumerate differently stay manual, exactly as
/// the hand walker had them: member/call chains are peeled
/// by `member_chain` (no generic descent), qualified names
/// walk only the computed key, vector/cast types report
/// through their own helpers, and `Iterator` expressions
/// are not descended (hand parity).
pub(crate) struct NewsWalker<'a> {
    pub(crate) src: &'a str,
    pub(crate) pkg: &'a str,
    pub(crate) imports: &'a [String],
    pub(crate) ctx: NewCtx,
    pub(crate) scope: &'a ExprScope<'a>,
    pub(crate) surface: &'a mut Surface,
}

impl<'ast> asc_frontend::visit::Visit<'ast> for NewsWalker<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "exhaustive expression mirror: one arm per expression kind, hand-walker order preserved"
    )]
    fn visit_expr(&mut self, expr: &'ast Expr) {
        match &expr.kind {
            ExprKind::New { callee, args } => {
                crate::asdoc::negarg::neg_uint_new(
                    self.pkg,
                    self.imports,
                    callee,
                    args,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
                classify_new_callee(
                    self.src,
                    self.pkg,
                    self.imports,
                    callee,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
                for arg in args {
                    self.visit_expr(arg);
                }
            }
            ExprKind::Call { callee, args } => {
                self.walk_call(callee, args);
            }
            ExprKind::Member { .. } => {
                crate::asdoc::member::member_chain(
                    self.src,
                    self.pkg,
                    self.imports,
                    expr,
                    false,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
            }
            ExprKind::Ident(name) => {
                root_ref(
                    name,
                    expr.span.offset,
                    false,
                    self.src,
                    self.pkg,
                    self.imports,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
            }
            ExprKind::As { value, ty }
            | ExprKind::Is { value, ty }
            | ExprKind::InstanceOf { value, ty } => {
                self.visit_expr(value);
                crate::asdoc::member::cast_refs(
                    self.src,
                    self.pkg,
                    self.imports,
                    ty,
                    self.ctx,
                    self.surface,
                );
            }
            ExprKind::Vector { ty, items } => {
                crate::asdoc::member::vector_arg_refs(
                    self.src,
                    self.pkg,
                    self.imports,
                    ty,
                    self.ctx,
                    self.surface,
                );
                for item in items {
                    self.visit_expr(item);
                }
            }
            ExprKind::Function(fun) => {
                crate::asdoc::nested::walk_literal(
                    self.src,
                    self.pkg,
                    self.imports,
                    fun,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
            }
            ExprKind::Array(items) | ExprKind::Paren(items) => {
                for item in items {
                    self.visit_expr(item);
                }
            }
            ExprKind::Object(pairs) => {
                for (_, value) in pairs {
                    self.visit_expr(value);
                }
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
            ExprKind::Assign { op, target, value } => {
                crate::asdoc::negarg::neg_uint_assign(
                    self.pkg,
                    self.imports,
                    target,
                    value,
                    *op,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
                self.visit_expr(target);
                self.visit_expr(value);
            }
            ExprKind::Unary { operand, .. }
            | ExprKind::Void(operand)
            | ExprKind::Delete(operand)
            | ExprKind::Box(operand)
            | ExprKind::ToObject(operand) => {
                self.visit_expr(operand);
            }
            ExprKind::Coerce { expr, .. } => {
                self.visit_expr(expr);
            }
            ExprKind::Xml { parts, .. } => {
                for part in parts {
                    self.visit_xml_part(part);
                }
            }
            ExprKind::Qualified(q) => {
                if let Some(computed) = &q.computed {
                    self.visit_expr(computed);
                }
            }
            _ => {}
        }
    }
}

impl NewsWalker<'_> {
    fn walk_call(&mut self, callee: &Expr, args: &[Expr]) {
        // A bare `trace(…)` call is replaced by a positionless
        // empty statement under the default `omitTrace`
        // (`NodeFactory.java:274-283`), so its arguments are
        // never evaluated (no diagnostics/warnings inside).
        if crate::asdoc::javapos::is_bare_trace(callee) {
            return;
        }
        crate::asdoc::negarg::neg_uint_call(
            self.pkg,
            self.imports,
            callee,
            args,
            self.ctx,
            self.scope,
            self.surface,
        );
        cast_call_warning(self.src, callee, self.surface);
        match &callee.kind {
            ExprKind::Ident(name) => {
                root_ref(
                    name,
                    callee.span.offset,
                    true,
                    self.src,
                    self.pkg,
                    self.imports,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
            }
            ExprKind::Member { .. } => {
                crate::asdoc::member::member_chain(
                    self.src,
                    self.pkg,
                    self.imports,
                    callee,
                    true,
                    self.ctx,
                    self.scope,
                    self.surface,
                );
            }
            _ => self.visit_expr(callee),
        }
        for arg in args {
            self.visit_expr(arg);
        }
    }
}
