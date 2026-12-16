//! Traversal core for the AST walker in `lint_ast` (split
//! out for the 400-line cap; same `AstLinter` type): the
//! `stmt`/`expr` dispatch matches with their rule hooks,
//! plus selector/qualified-name walking and the case-list,
//! for-loop, and try-statement shapes. Declaration-level
//! hooks (naming rules) stay in `lint_ast`.

use crate::lint::RuleId;
use crate::lint_ast::{AstLinter, Ctx};
use crate::lint_checks;
use crate::trivia::{Segment, split_gap};
use asc_frontend::ast::{
    Case, Expr, ExprKind, ForInBinding, ForInit, Qualified, Selector, SelectorKind, Stmt, XmlPart,
};
use asc_frontend::lexer::{Span, TokenKind};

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
        match stmt {
            Stmt::Block(stmts) => {
                if stmts.is_empty() {
                    self.note_empty_block(ctx);
                }
                self.many(stmts, Ctx::nested());
            }
            Stmt::Import(import) => {
                lint_checks::check_wildcard_import(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    import,
                );
            }
            Stmt::Empty
            | Stmt::Include(_)
            | Stmt::UseNamespace { .. }
            | Stmt::UsePragma(_)
            | Stmt::BinaryDef(_)
            | Stmt::Error(_)
            | Stmt::Break { .. }
            | Stmt::Continue { .. } => {}
            Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::DefaultXmlNamespace(expr) => {
                self.expr(expr);
            }
            Stmt::Var(def) => self.var_def(def, ctx),
            Stmt::Function(def) => self.function(def, true, ctx),
            Stmt::Class(def) => self.class(def, ctx),
            Stmt::Interface(def) => self.interface(def, ctx),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => self.if_stmt(cond, then_branch, else_branch.as_deref()),
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr(cond);
                self.stmt(body, Ctx::nested());
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => self.for_loop(init.as_ref(), cond.as_ref(), step.as_ref(), body),
            Stmt::ForIn {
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
            }
            Stmt::Switch { scrutinee, cases } => {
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
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => self.try_stmt(body, catches, finally.as_deref()),
            Stmt::Return { expr, .. } => {
                if let Some(expr) = expr {
                    self.expr(expr);
                }
            }
            Stmt::Labeled { body, .. } => self.stmt(body, Ctx::nested()),
            Stmt::SuperCall { args, .. } => {
                for arg in args {
                    self.expr(arg);
                }
            }
            Stmt::With { target, body } => {
                self.expr(target);
                self.stmt(body, Ctx::nested());
            }
            Stmt::NamespaceDef { value, .. } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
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

    /// Consume the next token-adjacent empty brace pair when
    /// it is the pair opening at `open` (body-brace alignment
    /// for class/interface/package/function bodies, whose
    /// pairs must not be mistaken for nested blocks).
    pub(crate) fn consume_pair(&mut self, open: Span) {
        if self.empty_braces.get(self.brace_cursor).map(|(s, _)| *s) == Some(open) {
            self.brace_cursor += 1;
        }
    }

    /// First `{` token at or after `offset`.
    pub(crate) fn first_open_brace_from(&self, offset: usize) -> Option<Span> {
        self.toks
            .iter()
            .find(|tok| matches!(tok.kind, TokenKind::LBrace) && tok.span.offset >= offset)
            .map(|tok| tok.span)
    }

    fn open_brace_for_close(&self, close: Span) -> Option<Span> {
        self.brace_match.get(&close.offset).copied()
    }

    fn has_comment_between(&self, start: usize, end: usize) -> bool {
        split_gap(&self.src[start..end]).map_or(true, |segs| {
            segs.iter()
                .any(|s| matches!(s, Segment::LineComment(_) | Segment::BlockComment(_)))
        })
    }

    /// `empty-function-body`: consume this function's body
    /// brace pair (alignment), then flag when `flag` (a
    /// non-constructor definition) and no comment sits inside.
    pub(crate) fn note_empty_function_body(
        &mut self,
        def: &asc_frontend::ast::FunctionDef,
        flag: bool,
    ) {
        let (Some(close), Some(open)) = (
            def.close_span,
            def.close_span.and_then(|c| self.open_brace_for_close(c)),
        ) else {
            return;
        };
        let commented = self.has_comment_between(open.end(), close.offset);
        self.consume_pair(open);
        if flag && !commented {
            lint_checks::push_diag(
                self.opts,
                self.out,
                self.suppressions,
                RuleId::EmptyFunctionBody,
                open,
                def.span.offset,
                "Function body must not be empty".to_string(),
            );
        }
    }

    /// `empty-nested-block`: consume the next empty brace
    /// pair (alignment), then flag when the block's parent
    /// is not a package/type/function body (`ctx.exempt`)
    /// and no comment sits inside.
    fn note_empty_block(&mut self, ctx: Ctx) {
        let Some((open, close_offset)) = self.empty_braces.get(self.brace_cursor).copied() else {
            return;
        };
        self.brace_cursor += 1;
        if !ctx.exempt && !self.has_comment_between(open.end(), close_offset) {
            lint_checks::push_diag(
                self.opts,
                self.out,
                self.suppressions,
                RuleId::EmptyNestedBlock,
                open,
                open.offset,
                "Block must not be empty".to_string(),
            );
        }
    }
}
