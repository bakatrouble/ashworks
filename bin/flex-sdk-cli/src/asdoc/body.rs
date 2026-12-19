//! Method-body statement walking: variable declarations, nested
//! function declarations/literals, loops, `try`/`catch`, labels
//! and `with`, collecting body-stage surface references (type
//! annotations on body declarations, catch types, break/continue
//! targets) and delegating expressions to `news`.
//!
//! Stage placement probed against the reference binary: body
//! references report after field references and are suppressed by
//! header, named-signature and literal-signature errors.
//!
//! Ported onto `asc_frontend::visit::Visit` in FLEX-306: the
//! hand recursion (`walk_stmt`/`walk_stmts`/`walk_var` in this
//! file, `walk_control` in `controlwalk`, `walk_try_stmt` in
//! `nested`) is now the `BodyWalker` visitor below plus
//! inherent methods in those two sibling modules. The
//! context the hand signatures threaded (`WalkState` plus the
//! `suppress_values` flag) is walker state; entries build a
//! fresh walker per function body, exactly as before.
//! Expression walking stays in `news` (`NewsWalker`).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::{Expr, FunctionDef, Stmt, StmtKind, VarDef};
use asc_frontend::visit::Visit;

use crate::asdoc::lint;
use crate::asdoc::nested;
use crate::asdoc::news::collect_news;
use crate::asdoc::precollect::{WalkState, break_ref};
use crate::asdoc::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, type_refs};

/// Walk one function body (method, package function, nested
/// declaration or literal) with a fresh function scope layered on
/// the outer (closure-captured) scope.
#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
pub(crate) fn walk_function_body(
    src: &str,
    pkg: &str,
    imports: &[String],
    fun: &FunctionDef,
    class: Option<&ClassInfo>,
    outer_locals: &HashSet<String>,
    outer_types: &HashMap<String, String>,
    outer_collided: &HashSet<String>,
    surface: &mut Surface,
) {
    let Some(body) = &fun.body else {
        return;
    };
    let mut locals = outer_locals.clone();
    let mut local_types = outer_types.clone();
    for param in &fun.sig.params {
        locals.insert(param.name.to_string());
        if let Some(ty) = &param.ty {
            local_types.insert(param.name.to_string(), ty.qualified());
        }
    }
    crate::asdoc::precollect::precollect(body, &mut locals, &mut local_types);
    let mut slot_map: HashMap<String, crate::asdoc::conflictlocal::SlotInfo> = HashMap::new();
    crate::asdoc::conflictlocal::seed_param_slots(&fun.sig.params, &mut slot_map);
    let own_collisions = crate::asdoc::conflict::rest_collisions(&fun.sig.params);
    let mut rest_collided = outer_collided.clone();
    for (name, _, _) in &own_collisions {
        rest_collided.insert(name.clone());
    }
    let uses_before: Vec<(String, usize)> = own_collisions
        .iter()
        .map(|(name, _, _)| {
            (
                name.clone(),
                surface.rest_uses.get(name).copied().unwrap_or(0),
            )
        })
        .collect();
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
        declared: crate::asdoc::lint::new_declared_map(),
        return_ty: fun
            .sig
            .return_type
            .as_ref()
            .map(asc_frontend::ast::TypeRef::qualified),
        slots: std::rc::Rc::new(std::cell::RefCell::new(slot_map)),
        rest_collided,
        catch_params: std::rc::Rc::new(HashSet::new()),
    };
    let mut walker = BodyWalker {
        src,
        pkg,
        imports,
        state,
        suppress: false,
        surface,
    };
    for stmt in body {
        walker.visit_stmt(stmt);
    }
    let BodyWalker { surface, .. } = walker;
    // A rest-collided name with no recorded use in this body
    // (nested closures included) reports at both parameters
    // (probed); recorded uses already reported at their sites.
    for (name, named_span, rest_span) in &own_collisions {
        let before = uses_before
            .iter()
            .find(|(n, _)| n == name)
            .map_or(0, |(_, count)| *count);
        if surface.rest_uses.get(name).copied().unwrap_or(0) == before {
            crate::asdoc::conflict::ambig_ref(surface, name, named_span.offset);
            crate::asdoc::conflict::ambig_ref(surface, name, rest_span.offset);
        }
    }
}

/// Walk a class initializer block in the class scope.
pub(crate) fn walk_initializer_block(
    src: &str,
    pkg: &str,
    imports: &[String],
    stmts: &[Stmt],
    class: Option<&ClassInfo>,
    surface: &mut Surface,
) {
    let mut locals: HashSet<String> = HashSet::new();
    let mut local_types: HashMap<String, String> = HashMap::new();
    crate::asdoc::precollect::precollect(stmts, &mut locals, &mut local_types);
    let state = WalkState {
        locals,
        local_types,
        class,
        labels: Vec::new(),
        declared: crate::asdoc::lint::new_declared_map(),
        return_ty: None,
        slots: std::rc::Rc::new(std::cell::RefCell::new(HashMap::new())),
        rest_collided: HashSet::new(),
        catch_params: std::rc::Rc::new(HashSet::new()),
    };
    let mut walker = BodyWalker {
        src,
        pkg,
        imports,
        state,
        suppress: false,
        surface,
    };
    for stmt in stmts {
        walker.visit_stmt(stmt);
    }
}

/// Body-stage statement/expression walker (see module doc).
/// `suppress` is the `with`-body `suppress_values` flag.
pub(crate) struct BodyWalker<'a> {
    pub(crate) src: &'a str,
    pub(crate) pkg: &'a str,
    pub(crate) imports: &'a [String],
    pub(crate) state: WalkState<'a>,
    pub(crate) suppress: bool,
    pub(crate) surface: &'a mut Surface,
}

impl BodyWalker<'_> {
    /// Collect expression references in the body context
    /// under the current scope/suppression state.
    pub(crate) fn news(&mut self, expr: &Expr, ctx: NewCtx) {
        let scope = self.state.scope(self.suppress);
        collect_news(
            self.src,
            self.pkg,
            self.imports,
            expr,
            ctx,
            &scope,
            self.surface,
        );
    }

    fn super_call(&mut self, args: &[Expr]) {
        for (index, arg) in args.iter().enumerate() {
            if let Some(offset) = crate::asdoc::lint::negative_literal(arg)
                && let Some(class) = self.state.class
            {
                self.surface
                    .neg_uint
                    .push(crate::asdoc::surface::NegUintCandidate {
                        offset,
                        kind: crate::asdoc::surface::NegUintKind::Arg(
                            crate::asdoc::surface::NegUintCallee::Super(class.owner.clone()),
                            index,
                        ),
                    });
            }
            self.news(arg, NewCtx::Body);
        }
    }
}

impl<'ast> Visit<'ast> for BodyWalker<'_> {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match &stmt.kind {
            StmtKind::Block(inner) => {
                for stmt in inner {
                    self.visit_stmt(stmt);
                }
            }
            StmtKind::Var(var) => {
                self.visit_var_def(var);
            }
            StmtKind::Function(fun) => {
                nested::walk_nested_function(
                    self.src,
                    self.pkg,
                    self.imports,
                    fun,
                    &self.state,
                    self.suppress,
                    self.surface,
                );
            }
            StmtKind::Expr(expr) => {
                self.news(expr, NewCtx::Body);
            }
            StmtKind::If { .. }
            | StmtKind::While { .. }
            | StmtKind::DoWhile { .. }
            | StmtKind::For { .. }
            | StmtKind::ForIn { .. }
            | StmtKind::Switch { .. } => {
                self.control_stmt(stmt);
            }
            StmtKind::Try { .. } => {
                self.try_stmt(stmt);
            }
            StmtKind::Return {
                expr: Some(expr), ..
            } => {
                lint::return_neg_uint_warning(self.surface, expr, self.state.return_ty.as_deref());
                self.news(expr, NewCtx::Body);
            }
            StmtKind::Throw(expr) => self.news(expr, NewCtx::Body),
            StmtKind::Break { label, span } => {
                break_ref(
                    self.src,
                    "break",
                    label.as_deref(),
                    span.offset,
                    &self.state.labels,
                    self.surface,
                );
            }
            StmtKind::Continue { label, span } => {
                break_ref(
                    self.src,
                    "continue",
                    label.as_deref(),
                    span.offset,
                    &self.state.labels,
                    self.surface,
                );
            }
            StmtKind::Labeled { label, body } => {
                // `declared`/`slots` are shared `Rc` cells, so
                // pushing/popping the label on the live state
                // matches the hand walker's cloned state.
                self.state.labels.push(label.to_string());
                self.visit_stmt(body);
                self.state.labels.pop();
            }
            StmtKind::With { target, body } => {
                self.news(target, NewCtx::Body);
                let was_suppressed = self.suppress;
                self.suppress = true;
                self.visit_stmt(body);
                self.suppress = was_suppressed;
            }
            StmtKind::SuperCall { args, .. } => {
                self.super_call(args);
            }
            _ => {}
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.news(expr, NewCtx::Body);
    }

    fn visit_var_def(&mut self, def: &'ast VarDef) {
        let scope = self.state.scope(self.suppress);
        for binding in &def.bindings {
            // Const redeclaration of the enclosing catch parameter:
            // its initializer illegally assigns the const slot
            // (probed); without an initializer it stays silent.
            let catch_reuse =
                def.is_const && self.state.catch_params.contains(binding.name.as_str());
            crate::asdoc::lint::binding_warnings(self.surface, def.is_const, binding, catch_reuse);
            if catch_reuse && binding.init.is_some() {
                crate::asdoc::conflict::body_ref(
                    self.surface,
                    binding.span.offset,
                    "Illegal assignment to a variable specified as constant.".to_string(),
                );
            }
            crate::asdoc::lint::dup_var_warning(
                self.surface,
                def.is_const,
                binding,
                &self.state.declared,
            );
            crate::asdoc::conflictlocal::local_conflict_check(
                self.surface,
                def.is_const,
                binding,
                &self.state.slots,
            );
            if let Some(ty) = &binding.ty {
                type_refs(
                    self.src,
                    self.pkg,
                    self.imports,
                    ty,
                    RefStage::Body,
                    RefKind::Type,
                    self.surface,
                );
            }
            if let Some(init) = &binding.init {
                collect_news(
                    self.src,
                    self.pkg,
                    self.imports,
                    init,
                    NewCtx::Body,
                    &scope,
                    self.surface,
                );
            }
        }
    }
}
