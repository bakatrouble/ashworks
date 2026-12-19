//! Control-flow statement walking for function bodies:
//! loops, `for-in`/`for each`, switch, try/catch, with, and
//! labels (split out of `precollect` for file size).
//!
//! FLEX-306: the former free `walk_control` recursion is now
//! inherent methods on `body::BodyWalker` (the `Visit`
//! walker in `body`), dispatched from its `visit_stmt` arm.
//! Visitation order is the hand walker's, per kind — note
//! `do-while` walks body before condition here (unlike the
//! flex-lint walker), matching the probed reference order
//! for body-stage references.

use asc_frontend::ast::{ExprKind, ForInBinding, ForInit, SelectorKind, Stmt, StmtKind};
use asc_frontend::visit::Visit;

use crate::asdoc::body::BodyWalker;
use crate::asdoc::surface::{NewCtx, RefStage, Surface, SurfaceRef};

impl BodyWalker<'_> {
    pub(crate) fn control_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                crate::asdoc::lint::assign_cond_warning(self.surface, cond);
                self.news(cond, NewCtx::Body);
                self.visit_stmt(then_branch);
                if let Some(other) = else_branch {
                    self.visit_stmt(other);
                }
            }
            StmtKind::While { cond, body } => {
                self.news(cond, NewCtx::Body);
                self.visit_stmt(body);
            }
            StmtKind::DoWhile { body, cond } => {
                self.visit_stmt(body);
                self.news(cond, NewCtx::Body);
            }
            StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                self.for_loop(init.as_ref(), cond.as_ref(), step.as_ref(), body);
            }
            StmtKind::ForIn {
                each,
                binding,
                target,
                body,
            } => {
                self.forin_binding(*each, binding);
                self.news(target, NewCtx::Body);
                self.visit_stmt(body);
            }
            StmtKind::Switch { scrutinee, cases } => {
                self.news(scrutinee, NewCtx::Body);
                for case in cases {
                    if let Some(value) = &case.value {
                        self.news(value, NewCtx::Body);
                    }
                    for stmt in &case.body {
                        self.visit_stmt(stmt);
                    }
                }
            }
            _ => {}
        }
    }

    fn for_loop(
        &mut self,
        init: Option<&ForInit>,
        cond: Option<&asc_frontend::ast::Expr>,
        step: Option<&asc_frontend::ast::Expr>,
        body: &Stmt,
    ) {
        match init {
            Some(ForInit::Var(var)) => {
                self.visit_var_def(var);
            }
            Some(ForInit::Expr(expr)) => {
                self.news(expr, NewCtx::Body);
            }
            None => {}
        }
        if let Some(cond) = cond {
            self.news(cond, NewCtx::Body);
        }
        if let Some(step) = step {
            self.news(step, NewCtx::Body);
        }
        self.visit_stmt(body);
    }

    fn forin_binding(&mut self, each: bool, binding: &ForInBinding) {
        match binding {
            ForInBinding::Var(var) => {
                self.visit_var_def(var);
                if !each && let Some(binding) = var.bindings.last() {
                    let leaf = binding
                        .ty
                        .as_ref()
                        .map(|ty| ty_leaf(&ty.head()).to_string());
                    forin_key_diag(self.surface, binding.span.offset, leaf.as_deref());
                }
            }
            ForInBinding::Expr(expr) => {
                self.news(expr, NewCtx::Body);
                if !each {
                    match &expr.kind {
                        ExprKind::Ident(name) => {
                            let leaf_owned: Option<String> = {
                                let slots = self.state.slots.borrow();
                                slots
                                    .get(name.as_str())
                                    .and_then(|slot| slot.ty.as_deref())
                                    .or_else(|| {
                                        self.state
                                            .local_types
                                            .get(name.as_str())
                                            .map(String::as_str)
                                    })
                                    .map(|q| ty_leaf(q).to_string())
                            };
                            forin_key_diag(self.surface, expr.span.offset, leaf_owned.as_deref());
                        }
                        ExprKind::Member { selector, .. }
                            if let SelectorKind::Name(field) = &selector.kind =>
                        {
                            let leaf = self
                                .state
                                .class
                                .and_then(|class| class.member_types.get(field.as_str()))
                                .map(|q| ty_leaf(q));
                            forin_key_diag(self.surface, selector.span.offset + 1, leaf);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Loop-variable key coercion for `for (… in …)` (never
/// `for each`, whose values are untyped `*`): iteration keys
/// are `String` (`[[NextName]]` assignment,
/// `NodeFactory.java:610-616`), coerced to the loop variable's
/// declared/existing type (`Context.java:765-791`): silent
/// for `String`/`Object`/untyped targets, the bad-boolean
/// lint warning for `Boolean`
/// (`LintEvaluator.java:902,1323,1651`), unrelated-type error
/// otherwise. Positions are the loop-variable name (selector
/// name for member targets). Redeclared loop variables report
/// the definition conflict instead (Conflict-stage abort
/// suppresses this Body diagnostic, probed).
fn forin_key_diag(surface: &mut Surface, offset: usize, leaf: Option<&str>) {
    match leaf {
        None | Some("String" | "Object" | "*") => {}
        Some("Boolean") => surface.warnings.push((
            offset,
            "String used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                .to_string(),
        )),
        Some(leaf) => {
            let mut reference = SurfaceRef::new(
                RefStage::Body,
                Vec::new(),
                vec![(
                    offset,
                    format!(
                        "Implicit coercion of a value of type String to an unrelated type {leaf}."
                    ),
                )],
            );
            reference.unconditional = true;
            surface.refs.push(reference);
        }
    }
}

fn ty_leaf(qualified: &str) -> &str {
    qualified
        .rsplit('.')
        .next()
        .unwrap_or(qualified)
        .trim_end_matches('?')
}
