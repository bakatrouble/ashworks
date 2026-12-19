//! Traversal core for the AST walker in `lint_ast` (split
//! out for the 400-line cap; same `AstLinter` type): the
//! `stmt`/`expr` dispatch matches with their rule hooks,
//! plus selector/qualified-name walking and the case-list,
//! for-loop, and try-statement shapes. Declaration-level
//! hooks (naming rules) stay in `lint_ast`.

use crate::asformat::lint_ast::{AstLinter, Ctx};
use crate::asformat::lint_checks;
use asc_frontend::ast::{
    Case, Expr, ExprKind, ForInBinding, ForInit, Qualified, Selector, SelectorKind, Stmt, StmtKind,
    XmlPart,
};

impl AstLinter<'_> {
    pub(crate) fn qualified(&mut self, q: &Qualified) {
        if let Some(qualifier) = &q.qualifier {
            self.expr(qualifier);
        }
        if let Some(computed) = &q.computed {
            self.expr(computed);
        }
    }

    pub(crate) fn selector(&mut self, selector: &Selector) {
        self.selector_kind(&selector.kind);
    }

    pub(crate) fn selector_kind(&mut self, kind: &SelectorKind) {
        match kind {
            SelectorKind::Computed(expr) => self.expr(expr),
            SelectorKind::Qualified(q) => self.qualified(q),
            SelectorKind::Descendants(inner) => self.selector_kind(inner),
            SelectorKind::Filter(exprs) => {
                for expr in exprs {
                    self.expr(expr);
                }
            }
            SelectorKind::Name(_) | SelectorKind::ApplyType(_) => {}
        }
    }

    pub(crate) fn cases(&mut self, cases: &[Case]) {
        for case in cases {
            if let Some(value) = &case.value {
                self.expr(value);
            }
            self.many(&case.body, Ctx::nested());
        }
    }

    pub(crate) fn for_loop(
        &mut self,
        init: Option<&ForInit>,
        cond: Option<&Expr>,
        step: Option<&Expr>,
        body: &Stmt,
    ) {
        match init {
            Some(ForInit::Var(def)) => self.var_def(def, Ctx::nested()),
            Some(ForInit::Expr(expr)) => self.expr(expr),
            None => {}
        }
        if let Some(cond) = cond {
            self.expr(cond);
        }
        if let Some(step) = step {
            self.expr(step);
        }
        self.stmt(body, Ctx::nested());
    }

    pub(crate) fn try_stmt(
        &mut self,
        body: &Stmt,
        catches: &[asc_frontend::ast::Catch],
        finally: Option<&Stmt>,
    ) {
        self.stmt(body, Ctx::nested());
        for catch in catches {
            self.param(&catch.param);
            self.stmt(&catch.body, Ctx::nested());
        }
        if let Some(finally) = finally {
            self.stmt(finally, Ctx::nested());
        }
    }
    pub(crate) fn stmt(&mut self, stmt: &Stmt, ctx: Ctx) {
        if self.stmt_flow(stmt) {
            return;
        }
        match &stmt.kind {
            StmtKind::Block(stmts) => {
                if stmts.is_empty() {
                    self.note_empty_block(ctx);
                }
                self.many(stmts, Ctx::nested());
            }
            StmtKind::Import(import) => {
                lint_checks::check_wildcard_import(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    import,
                );
                self.check_import_end(import.span.offset);
            }
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::Error(_)
            // Flow variants were handled by `stmt_flow` above.
            | StmtKind::If { .. }
            | StmtKind::While { .. }
            | StmtKind::DoWhile { .. }
            | StmtKind::For { .. }
            | StmtKind::ForIn { .. }
            | StmtKind::Switch { .. }
            | StmtKind::Try { .. } => {}
            StmtKind::Expr(expr) | StmtKind::DefaultXmlNamespace(expr) => {
                self.expr(expr);
                self.check_stmt_end(expr.span.end());
            }
            StmtKind::Throw(expr) => {
                self.check_throw_restricted(expr);
                self.expr(expr);
                self.check_stmt_end(expr.span.end());
            }
            StmtKind::UseNamespace { span, .. } => {
                self.check_stmt_end(span.end());
            }
            StmtKind::Break { label, span } | StmtKind::Continue { label, span } => {
                self.check_flow_end(span.offset, label.as_deref());
            }
            StmtKind::Var(def) => {
                self.check_var_end(def);
                self.var_def(def, ctx);
            }
            StmtKind::Function(def) => self.function(def, true, ctx),
            StmtKind::Class(def) => self.class(def, ctx),
            StmtKind::Interface(def) => self.interface(def, ctx),
            StmtKind::Return { expr, span } => {
                if let Some(expr) = expr {
                    self.expr(expr);
                    self.check_stmt_end(expr.span.end());
                } else {
                    self.check_stmt_end(span.offset);
                }
            }
            StmtKind::Labeled { body, .. } => self.stmt(body, Ctx::nested()),
            StmtKind::SuperCall { args, span } => {
                for arg in args {
                    self.expr(arg);
                }
                if let Some(end) = self.matching_paren_end(span.offset) {
                    self.check_stmt_end(end);
                }
            }
            StmtKind::With { target, body } => {
                self.expr(target);
                self.stmt(body, Ctx::nested());
            }
            StmtKind::NamespaceDef {
                name_span, value, ..
            } => match value {
                Some(value) => {
                    self.expr(value);
                    self.check_stmt_end(value.span.end());
                }
                None => {
                    if let Some(name_span) = name_span {
                        self.check_stmt_end(name_span.end());
                    }
                }
            },
        }
    }

    pub(crate) fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Ident(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Error(_) => {}
            ExprKind::Xml { parts, .. } => {
                for part in parts {
                    if let XmlPart::Expr(inner) = part {
                        self.expr(inner);
                    }
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Array(items) | ExprKind::Paren(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            ExprKind::Void(inner) => {
                lint_checks::check_void(self.opts, self.out, self.suppressions, expr);
                self.expr(inner);
            }
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Delete(inner)
            | ExprKind::Coerce { expr: inner, .. } => self.expr(inner),
            ExprKind::Iterator(iter) => {
                self.expr(&iter.object);
                self.expr(&iter.index);
            }
            ExprKind::Object(fields) => {
                lint_checks::check_object(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    expr,
                    fields,
                );
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            ExprKind::Function(def) => self.function(def, false, Ctx::nested()),
            ExprKind::Member { base, selector } => {
                self.expr(base);
                self.selector(selector);
            }
            ExprKind::Qualified(q) => self.qualified(q),
            ExprKind::Call { callee, args } => self.call_like(callee, args, true),
            ExprKind::New { callee, args } => self.call_like(callee, args, false),
            ExprKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            ExprKind::Binary { op, left, right } => {
                lint_checks::check_binary(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    *op,
                    left,
                    right,
                );
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Unary { operand, .. } => self.expr(operand),
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(cond);
                self.expr(then_branch);
                self.expr(else_branch);
            }
            ExprKind::As { value, .. } => self.expr(value),
            ExprKind::Is { value, .. } | ExprKind::InstanceOf { value, .. } => {
                lint_checks::check_unsafe_negation(
                    self.opts,
                    self.out,
                    self.suppressions,
                    expr.span,
                    value,
                );
                self.expr(value);
            }
        }
    }

    /// Flow-statement arms of `stmt` (extracted for the
    /// line cap): returns `true` when handled.
    fn stmt_flow(&mut self, stmt: &Stmt) -> bool {
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.if_stmt(cond, then_branch, else_branch.as_deref());
                true
            }
            StmtKind::While { cond, body } => {
                self.expr(cond);
                self.stmt(body, Ctx::nested());
                true
            }
            StmtKind::DoWhile { body, cond } => {
                self.expr(cond);
                self.stmt(body, Ctx::nested());
                self.check_do_while_end(cond);
                true
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                self.for_loop(init.as_ref(), cond.as_ref(), step.as_ref(), body);
                true
            }
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    ForInBinding::Var(def) => self.var_def(def, Ctx::nested()),
                    ForInBinding::Expr(expr) => self.expr(expr),
                }
                self.expr(target);
                self.stmt(body, Ctx::nested());
                true
            }
            StmtKind::Switch { scrutinee, cases } => {
                lint_checks::check_switch_default(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    scrutinee,
                    cases,
                );
                self.expr(scrutinee);
                self.cases(cases);
                true
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                self.try_stmt(body, catches, finally.as_deref());
                true
            }
            _ => false,
        }
    }

    fn if_stmt(&mut self, cond: &Expr, then_branch: &Stmt, else_branch: Option<&Stmt>) {
        lint_checks::check_if_boolean(self.opts, self.out, self.suppressions, self.toks, cond);
        self.expr(cond);
        self.stmt(then_branch, Ctx::nested());
        if let Some(else_branch) = else_branch {
            self.stmt(else_branch, Ctx::nested());
        }
    }

    fn call_like(&mut self, callee: &Expr, args: &[Expr], is_call: bool) {
        if is_call {
            lint_checks::check_trace(self.opts, self.out, self.suppressions, callee);
            self.check_string_event(callee, args);
            self.check_constructor_dispatch(callee);
        }
        self.expr(callee);
        for arg in args {
            self.expr(arg);
        }
    }
}
