//! Semantics: control-flow statement walks for the coercion pass
//! (for/for-in/try/switch) driven from `coerce_stmt.rs`.

use super::coerce_walk::WalkState;
use super::core::Resolver;
use asc_parser::ast::{Case, Catch, Expr, ForInBinding, ForInit, Stmt, StmtKind};
use std::collections::HashMap;

impl Resolver {
    pub(crate) fn walk_for_stmt(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        init: Option<&ForInit>,
        cond: Option<&Expr>,
        step: Option<&Expr>,
        body: &Stmt,
    ) {
        match init {
            Some(ForInit::Var(v)) => {
                let fake = Stmt::new(StmtKind::Var(v.clone()));
                self.walk_stmt(file, state, &fake);
            }
            Some(ForInit::Expr(e)) => self.walk_expr(file, state, e),
            None => {}
        }
        if let Some(cond) = cond {
            self.walk_expr(file, state, cond);
        }
        if let Some(step) = step {
            self.walk_expr(file, state, step);
        }
        self.walk_stmt(file, state, body);
    }

    pub(crate) fn walk_forin_stmt(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        binding: &ForInBinding,
        target: &Expr,
        body: &Stmt,
    ) {
        match binding {
            ForInBinding::Var(v) => {
                let fake = Stmt::new(StmtKind::Var(v.clone()));
                self.walk_stmt(file, state, &fake);
            }
            ForInBinding::Expr(e) => self.walk_expr(file, state, e),
        }
        self.walk_expr(file, state, target);
        self.walk_stmt(file, state, body);
    }

    pub(crate) fn walk_try_stmt(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        body: &Stmt,
        catches: &[Catch],
        finally: Option<&Stmt>,
    ) {
        self.walk_stmt(file, state, body);
        for catch in catches {
            let mut locals = HashMap::new();
            if let Some(ty) = &catch.param.ty {
                locals.insert(catch.param.name.clone(), ty.qualified());
            }
            state.locals.push(locals);
            self.walk_stmt(file, state, &catch.body);
            state.locals.pop();
        }
        if let Some(fin) = finally {
            self.walk_stmt(file, state, fin);
        }
    }

    pub(crate) fn walk_switch_stmt(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        scrutinee: &Expr,
        cases: &[Case],
    ) {
        self.walk_expr(file, state, scrutinee);
        for case in cases {
            if let Some(value) = &case.value {
                self.walk_expr(file, state, value);
            }
            for s in &case.body {
                self.walk_stmt(file, state, s);
            }
        }
    }
}
