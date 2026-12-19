//! Function-scope name precollection for body walking:
//! hoisted `var` bindings and nested function declarations
//! (catch parameters are scoped to their catch block instead).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{ForInBinding, ForInit, Stmt, StmtKind, VarDef};

use crate::asdoc::news::ExprScope;
use crate::asdoc::surface::{ClassInfo, RefStage, Surface, SurfaceRef};

/// Function-scoped hoisted names: `var` bindings and nested
/// function declarations anywhere in the body (not descending
/// into nested function bodies). Catch parameters are excluded —
/// they are scoped to their catch block (probed).
pub(crate) fn precollect(
    stmts: &[Stmt],
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Var(var) => collect_var(var, locals, local_types),
            StmtKind::Function(fun) => {
                if let Some(name) = &fun.name {
                    locals.insert(name.to_string());
                }
            }
            StmtKind::Block(inner) => precollect(inner, locals, local_types),
            StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                precollect_stmt(then_branch, locals, local_types);
                if let Some(other) = else_branch {
                    precollect_stmt(other, locals, local_types);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::Labeled { body, .. }
            | StmtKind::With { body, .. } => {
                precollect_stmt(body, locals, local_types);
            }
            StmtKind::For { init, body, .. } => {
                if let Some(ForInit::Var(var)) = init {
                    collect_var(var, locals, local_types);
                }
                precollect_stmt(body, locals, local_types);
            }
            StmtKind::ForIn { binding, body, .. } => {
                if let ForInBinding::Var(var) = binding {
                    collect_var(var, locals, local_types);
                }
                precollect_stmt(body, locals, local_types);
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    precollect(&case.body, locals, local_types);
                }
            }
            StmtKind::Try {
                body,
                catches,
                finally,
                ..
            } => {
                precollect_stmt(body, locals, local_types);
                for catch in catches {
                    precollect_stmt(&catch.body, locals, local_types);
                }
                if let Some(fin) = finally {
                    precollect_stmt(fin, locals, local_types);
                }
            }
            _ => {}
        }
    }
}

fn precollect_stmt(
    stmt: &Stmt,
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    precollect(std::slice::from_ref(stmt), locals, local_types);
}

fn collect_var(
    var: &VarDef,
    locals: &mut HashSet<String>,
    local_types: &mut HashMap<String, String>,
) {
    for binding in &var.bindings {
        locals.insert(binding.name.to_string());
        if let Some(ty) = &binding.ty {
            local_types
                .entry(binding.name.to_string())
                .or_insert_with(|| ty.qualified());
        }
    }
}

pub(crate) fn break_ref(
    src: &str,
    keyword: &str,
    label: Option<&str>,
    span_offset: usize,
    labels: &[String],
    surface: &mut Surface,
) {
    let Some(label) = label else {
        return;
    };
    if labels.iter().any(|known| known == label) {
        return;
    }
    // The reference caret sits at the label name (probed); the AST
    // span ends at the keyword, so locate the label from there.
    let offset = src[span_offset..]
        .find(label)
        .map_or(span_offset, |pos| span_offset + pos);
    surface.refs.push(SurfaceRef::new(
        RefStage::Body,
        Vec::new(),
        vec![(
            offset,
            format!("Target of {keyword} statement was not found."),
        )],
    ));
}

pub(crate) struct WalkState<'a> {
    pub(crate) locals: HashSet<String>,
    pub(crate) local_types: HashMap<String, String>,
    pub(crate) class: Option<&'a ClassInfo>,
    pub(crate) labels: Vec<String>,
    /// Function-scope `DuplicateVariableDef` tracking, shared
    /// across nested blocks of one function (see `lint`).
    pub(crate) declared: crate::asdoc::lint::DeclaredMap,
    /// Declared return type token of the enclosing function
    /// (`NegativeUintLiteral` return checks).
    pub(crate) return_ty: Option<String>,
    /// Function-scope original slots for definition-conflict
    /// checks (parameters seed it; see `conflict`).
    pub(crate) slots:
        std::rc::Rc<std::cell::RefCell<HashMap<String, crate::asdoc::conflictlocal::SlotInfo>>>,
    /// Rest-parameter collision names visible here (own
    /// function's plus enclosing functions').
    pub(crate) rest_collided: HashSet<String>,
    /// Catch parameter names of the enclosing catch block
    /// (const redeclarations of them are illegal assignments).
    pub(crate) catch_params: std::rc::Rc<HashSet<String>>,
}

impl WalkState<'_> {
    pub(crate) fn scope(&self, suppress_values: bool) -> ExprScope<'_> {
        ExprScope {
            locals: &self.locals,
            local_types: &self.local_types,
            class: self.class,
            suppress_values,
            rest_collided: Some(&self.rest_collided),
        }
    }
}
