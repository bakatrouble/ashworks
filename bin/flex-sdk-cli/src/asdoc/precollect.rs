//! Function-scope name precollection for body walking:
//! hoisted `var` bindings and nested function declarations
//! (catch parameters are scoped to their catch block instead).
//!
//! Ported onto `asc_frontend::visit::Visit` in FLEX-306: the
//! collector overrides only the nodes that contribute or
//! stop names (var definitions collect, function
//! definitions record their name without descending, class
//! and interface definitions stop the walk — matching the
//! hand matcher's `_ => {}` arms); every container shape
//! (blocks, branches, loops, switch cases, try/catch) is
//! enumerated by the default `walk_stmt`.

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{FunctionDef, Stmt, VarDef};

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
    let mut collector = Precollector {
        locals,
        local_types,
    };
    for stmt in stmts {
        asc_frontend::visit::Visit::visit_stmt(&mut collector, stmt);
    }
}

struct Precollector<'a> {
    locals: &'a mut HashSet<String>,
    local_types: &'a mut HashMap<String, String>,
}

impl Precollector<'_> {
    fn collect_var(&mut self, var: &VarDef) {
        for binding in &var.bindings {
            self.locals.insert(binding.name.to_string());
            if let Some(ty) = &binding.ty {
                self.local_types
                    .entry(binding.name.to_string())
                    .or_insert_with(|| ty.qualified());
            }
        }
    }

    fn collect_function_name(&mut self, fun: &FunctionDef) {
        if let Some(name) = &fun.name {
            self.locals.insert(name.to_string());
        }
    }
}

impl<'ast> asc_frontend::visit::Visit<'ast> for Precollector<'_> {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match &stmt.kind {
            // Nested declarations: record the name, never
            // descend (their bodies are a different scope).
            asc_frontend::ast::StmtKind::Function(fun) => {
                self.collect_function_name(fun);
            }
            asc_frontend::ast::StmtKind::Class(_) | asc_frontend::ast::StmtKind::Interface(_) => {}
            _ => asc_frontend::visit::walk_stmt(self, stmt),
        }
    }

    fn visit_var_def(&mut self, var: &'ast VarDef) {
        // Bindings only: initializers are not descended, so
        // literals inside them contribute nothing (hand
        // `collect_var` parity).
        self.collect_var(var);
    }

    /// Function literals reached through expressions inside
    /// walked statements: same no-descend rule as statement
    /// declarations (their names are `None` in practice).
    fn visit_function_def(&mut self, fun: &'ast FunctionDef) {
        self.collect_function_name(fun);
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
