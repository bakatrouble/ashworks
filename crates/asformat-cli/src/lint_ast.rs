//! AST-shape rules: `no-duplicate-keys`, `no-if-boolean`,
//! `unsafe-negation`, and `valid-typeof`.
//!
//! Each mirrors the corresponding Royale node visitor
//! (`NoDuplicateObjectKeysRule`, `NoIfBooleanLiteralRule`,
//! `UnsafeNegationRule`, `ValidTypeofRule`), including its
//! directness: a parenthesized operand is a distinct node in
//! Royale's AST and remains a `Paren` node here, so e.g.
//! `if ((true))` and `(typeof x) == "int"` are not flagged —
//! exactly as in Royale. No rule here needs name resolution:
//! every test is on node kinds and literal payloads.
//!
//! The one position the AST cannot supply is an object-literal
//! key (`ObjectKey` has no span in `asc-frontend`), recovered
//! from the token stream by `lint_tokens::object_key_span` with
//! the object literal's span as fallback.

use crate::lint::{Diagnostic, LintOptions};
use crate::lint_checks;
use crate::lint_suppress::Suppressions;
use asc_frontend::ast::{
    Case, ClassDef, Expr, ExprKind, ForInBinding, ForInit, FunctionDef, InterfaceDef,
    InterfaceMember, Param, Program, Qualified, Selector, SelectorKind, Stmt, VarDef,
};
use asc_frontend::lexer::Token;

/// Walk a parsed program, appending findings from the enabled
/// AST-shape rules.
pub(crate) fn lint_ast(
    program: &Program,
    toks: &[Token],
    opts: &LintOptions,
    suppressions: &Suppressions,
    out: &mut Vec<Diagnostic>,
) {
    let mut linter = AstLinter {
        toks,
        opts,
        suppressions,
        out,
    };
    for package in &program.packages {
        for item in &package.items {
            if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                linter.stmt(stmt);
            }
        }
    }
    for stmt in &program.statements {
        linter.stmt(stmt);
    }
}

struct AstLinter<'a> {
    toks: &'a [Token],
    opts: &'a LintOptions,
    suppressions: &'a Suppressions,
    out: &'a mut Vec<Diagnostic>,
}

impl AstLinter<'_> {
    fn many(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    fn param(&mut self, param: &Param) {
        if let Some(default) = &param.default {
            self.expr(default);
        }
    }

    fn var_def(&mut self, def: &VarDef) {
        for binding in &def.bindings {
            if let Some(init) = &binding.init {
                self.expr(init);
            }
        }
    }

    fn function(&mut self, def: &FunctionDef) {
        for param in &def.sig.params {
            self.param(param);
        }
        if let Some(body) = &def.body {
            self.many(body);
        }
    }

    fn class(&mut self, def: &ClassDef) {
        self.many(&def.members);
    }

    fn interface(&mut self, def: &InterfaceDef) {
        for member in &def.members {
            match member {
                InterfaceMember::Method { sig, .. } => {
                    for param in &sig.params {
                        self.param(param);
                    }
                }
                InterfaceMember::Init(stmts) => self.many(stmts),
            }
        }
    }

    fn qualified(&mut self, q: &Qualified) {
        if let Some(qualifier) = &q.qualifier {
            self.expr(qualifier);
        }
        if let Some(computed) = &q.computed {
            self.expr(computed);
        }
    }

    fn selector(&mut self, selector: &Selector) {
        self.selector_kind(&selector.kind);
    }

    fn selector_kind(&mut self, kind: &SelectorKind) {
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

    fn cases(&mut self, cases: &[Case]) {
        for case in cases {
            if let Some(value) = &case.value {
                self.expr(value);
            }
            self.many(&case.body);
        }
    }

    fn for_loop(
        &mut self,
        init: Option<&ForInit>,
        cond: Option<&Expr>,
        step: Option<&Expr>,
        body: &Stmt,
    ) {
        match init {
            Some(ForInit::Var(def)) => self.var_def(def),
            Some(ForInit::Expr(expr)) => self.expr(expr),
            None => {}
        }
        if let Some(cond) = cond {
            self.expr(cond);
        }
        if let Some(step) = step {
            self.expr(step);
        }
        self.stmt(body);
    }

    fn try_stmt(
        &mut self,
        body: &Stmt,
        catches: &[asc_frontend::ast::Catch],
        finally: Option<&Stmt>,
    ) {
        self.stmt(body);
        for catch in catches {
            self.param(&catch.param);
            self.stmt(&catch.body);
        }
        if let Some(finally) = finally {
            self.stmt(finally);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Block(stmts) => self.many(stmts),
            Stmt::Empty
            | Stmt::Import(_)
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
            Stmt::Var(def) => self.var_def(def),
            Stmt::Function(def) => self.function(def),
            Stmt::Class(def) => self.class(def),
            Stmt::Interface(def) => self.interface(def),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                lint_checks::check_if_boolean(
                    self.opts,
                    self.out,
                    self.suppressions,
                    self.toks,
                    cond,
                );
                self.expr(cond);
                self.stmt(then_branch);
                if let Some(else_branch) = else_branch {
                    self.stmt(else_branch);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr(cond);
                self.stmt(body);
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
                    ForInBinding::Var(def) => self.var_def(def),
                    ForInBinding::Expr(expr) => self.expr(expr),
                }
                self.expr(target);
                self.stmt(body);
            }
            Stmt::Switch { scrutinee, cases } => {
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
            Stmt::Labeled { body, .. } => self.stmt(body),
            Stmt::SuperCall { args, .. } => {
                for arg in args {
                    self.expr(arg);
                }
            }
            Stmt::With { target, body } => {
                self.expr(target);
                self.stmt(body);
            }
            Stmt::NamespaceDef { value, .. } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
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
                    if let asc_frontend::ast::XmlPart::Expr(inner) = part {
                        self.expr(inner);
                    }
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Array(items) | ExprKind::Paren(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Delete(inner)
            | ExprKind::Void(inner)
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
            ExprKind::Function(def) => self.function(def),
            ExprKind::Member { base, selector } => {
                self.expr(base);
                self.selector(selector);
            }
            ExprKind::Qualified(q) => self.qualified(q),
            ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
                self.expr(callee);
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            ExprKind::Binary { op, left, right } => {
                lint_checks::check_binary(
                    self.opts,
                    self.out,
                    self.suppressions,
                    expr,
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
}
