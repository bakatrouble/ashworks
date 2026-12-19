//! Semantics: Collection: branching statements (`if`, loops, `try`).
//!
//! Split out of `collect_stmt` so that file stays under the layout cap;
//! behavior is unchanged.

use super::collect_visit::CollectVisitor;
use super::core::{Resolver, UseKind};
use super::symbols::{BindingKind, ScopeId};
use asc_parser::ast::{Catch, Expr, ForInBinding, ForInit, Stmt};

impl CollectVisitor<'_> {
    /// `if` / `else`: condition plus both branches.
    /// `if` / `else`: condition plus both branches.
    pub(crate) fn collect_if(
        &mut self,
        cond: &Expr,
        then_branch: &Stmt,
        else_branch: Option<&Stmt>,
    ) {
        let file = self.file;
        let scope = self.scope;
        self.resolver.check_assign_in_cond(file, scope, cond);
        self.collect_expr(cond);
        self.collect_stmt(then_branch);
        if let Some(e) = else_branch {
            self.collect_stmt(e);
        }
    }

    /// `for` loops: initializer, condition, step, body.

    /// `for` loops: initializer, condition, step, body.
    pub(crate) fn collect_for(
        &mut self,
        init: Option<&ForInit>,
        cond: Option<&Expr>,
        step: Option<&Expr>,
        body: &Stmt,
    ) {
        let file = self.file;
        let scope = self.scope;
        if let Some(init) = init {
            match init {
                ForInit::Var(v) => self.collect_var(v, true),
                ForInit::Expr(e) => self.collect_expr(e),
            }
        }
        if let Some(cond) = cond {
            self.resolver.check_assign_in_cond(file, scope, cond);
            self.collect_expr(cond);
        }
        if let Some(step) = step {
            self.collect_expr(step);
        }
        self.collect_stmt(body);
    }

    /// `for-in` loops: binding target plus body.

    /// `for-in` loops: binding target plus body.
    pub(crate) fn collect_for_in(&mut self, binding: &ForInBinding, target: &Expr, body: &Stmt) {
        let file = self.file;
        let scope = self.scope;
        match binding {
            ForInBinding::Var(v) => {
                self.collect_var(v, true);
            }
            ForInBinding::Expr(e) => self.collect_expr(e),
        }
        self.collect_expr(target);
        self.collect_stmt(body);
    }

    /// `try`/`catch`/`finally`: catch params hoist like vars.

    /// `try`/`catch`/`finally`: catch params hoist like vars.
    pub(crate) fn collect_try(&mut self, body: &Stmt, catches: &[Catch], finally: Option<&Stmt>) {
        let file = self.file;
        let scope = self.scope;
        self.collect_stmt(body);
        // Sequential same-name catches share one hoisted binding (see
        // module docs); the first catch's type wins so bodies never check
        // against a later catch's type (`catch (e:Custom1)` then
        // `catch (e:Error)`: `e.kind()` checks as `Custom1`). A
        // pre-existing same-name `var` still shadows correctly — only
        // same-try repeats collapse.
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for c in catches {
            if c.param.ty.is_none() {
                self.resolver
                    .warn_missing_param_type(file, c.param.span, &c.param.name);
            }
            if let Some(ty) = &c.param.ty {
                self.resolver.collect_type(file, scope, ty, UseKind::Type);
            }
            if seen.insert(c.param.name.clone()) {
                // Catch parameters hoist like vars (see module docs).
                let target = self.resolver.hoist_scope(scope);
                self.resolver
                    .bind(target, &c.param.name, BindingKind::Param, c.param.span);
                self.resolver
                    .record_decl(file, target, &c.param.name, c.param.ty.as_ref());
            }
            self.collect_stmt(&c.body);
        }
        if let Some(f) = finally {
            self.collect_stmt(f);
        }
    }
}
