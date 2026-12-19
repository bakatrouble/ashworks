//! Semantics: Collection: branching statements (`if`, loops, `try`).
//!
//! Split out of `collect_stmt` so that file stays under the layout cap;
//! behavior is unchanged.

use super::core::{Resolver, UseKind};
use super::symbols::{BindingKind, ScopeId};
use asc_parser::ast::{Catch, Expr, ForInBinding, ForInit, Stmt};

impl Resolver {
    /// `if` / `else`: condition plus both branches.
    pub(crate) fn collect_if(
        &mut self,
        file: usize,
        scope: ScopeId,
        cond: &Expr,
        then_branch: &Stmt,
        else_branch: Option<&Stmt>,
    ) {
        self.check_assign_in_cond(file, scope, cond);
        self.collect_expr(file, scope, cond);
        self.collect_stmt(file, scope, then_branch);
        if let Some(e) = else_branch {
            self.collect_stmt(file, scope, e);
        }
    }

    /// `for` loops: initializer, condition, step, body.
    pub(crate) fn collect_for(
        &mut self,
        file: usize,
        scope: ScopeId,
        init: Option<&ForInit>,
        cond: Option<&Expr>,
        step: Option<&Expr>,
        body: &Stmt,
    ) {
        if let Some(init) = init {
            match init {
                ForInit::Var(v) => self.collect_var(file, scope, v, true),
                ForInit::Expr(e) => self.collect_expr(file, scope, e),
            }
        }
        if let Some(cond) = cond {
            self.check_assign_in_cond(file, scope, cond);
            self.collect_expr(file, scope, cond);
        }
        if let Some(step) = step {
            self.collect_expr(file, scope, step);
        }
        self.collect_stmt(file, scope, body);
    }

    /// `for-in` loops: binding target plus body.
    pub(crate) fn collect_for_in(
        &mut self,
        file: usize,
        scope: ScopeId,
        binding: &ForInBinding,
        target: &Expr,
        body: &Stmt,
    ) {
        match binding {
            ForInBinding::Var(v) => {
                self.collect_var(file, scope, v, true);
            }
            ForInBinding::Expr(e) => self.collect_expr(file, scope, e),
        }
        self.collect_expr(file, scope, target);
        self.collect_stmt(file, scope, body);
    }

    /// `try`/`catch`/`finally`: catch params hoist like vars.
    pub(crate) fn collect_try(
        &mut self,
        file: usize,
        scope: ScopeId,
        body: &Stmt,
        catches: &[Catch],
        finally: Option<&Stmt>,
    ) {
        self.collect_stmt(file, scope, body);
        // Sequential same-name catches share one hoisted binding (see
        // module docs); the first catch's type wins so bodies never check
        // against a later catch's type (`catch (e:Custom1)` then
        // `catch (e:Error)`: `e.kind()` checks as `Custom1`). A
        // pre-existing same-name `var` still shadows correctly — only
        // same-try repeats collapse.
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for c in catches {
            if c.param.ty.is_none() {
                self.warn_missing_param_type(file, c.param.span, &c.param.name);
            }
            if let Some(ty) = &c.param.ty {
                self.collect_type(file, scope, ty, UseKind::Type);
            }
            if seen.insert(c.param.name.clone()) {
                // Catch parameters hoist like vars (see module docs).
                let target = self.hoist_scope(scope);
                self.bind(target, &c.param.name, BindingKind::Param, c.param.span);
                self.record_decl(file, target, &c.param.name, c.param.ty.as_ref());
            }
            self.collect_stmt(file, scope, &c.body);
        }
        if let Some(f) = finally {
            self.collect_stmt(file, scope, f);
        }
    }
}
