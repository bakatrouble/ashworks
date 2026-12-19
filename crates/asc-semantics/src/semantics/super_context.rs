//! Semantics: `super` expression/statement contexts
//! (`kError_InvalidSuperExpression` 1006 / `kError_InvalidSuperStatement`
//! 1007, `FlowAnalyzer.java:5791-5851`).
//!
//! Reference-probed contexts: static members (`error_this`,
//! `:4901-4909`), anonymous nested closures (`global_this`,
//! re-evaluated at `:2474`), and package level are invalid;
//! instance members, constructors, member initializers, and named
//! nested definitions inside instance members are valid. Named
//! definitions keep the surrounding context (`:2402-2405`).
//! Repetition: value-position `super` reports twice in class
//! contexts (GET-expression evaluation), store/call-base once;
//! package level and inherited invalidity report once. A direct
//! `super(...)` statement (1007) is valid only in a direct
//! constructor body (`super_statement` context, `:5819-5824`).

use super::core::{Resolver, Use, UseKind};
use super::symbols::{ScopeId, Severity};
use asc_parser::ast::{Expr, FunctionDef};
use asc_parser::diag::AscCode;
use asc_parser::lexer::Span;

/// Collection context of one enclosing function for the
/// `super`-context check (`FlowAnalyzer.java:5793` `this_contexts`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FnCtx {
    pub(crate) is_static: bool,
    /// Named definition vs. anonymous function expression.
    pub(crate) is_named: bool,
    pub(crate) is_ctor: bool,
}

impl FnCtx {
    pub(crate) fn for_def(f: &FunctionDef, enclosing_class: Option<&str>) -> Self {
        Self {
            is_static: f.attrs.iter().any(|a| a == "static"),
            is_named: f.name.is_some(),
            is_ctor: f
                .name
                .as_ref()
                .is_some_and(|name| enclosing_class == Some(name.as_str())),
        }
    }
}

/// Syntactic position of a `super` head during collection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SuperPos {
    /// Value load (`super.f`, bare `super`, arguments).
    #[default]
    Value,
    /// Assignment/increment target base (`super.f = …`, `super.f++`).
    Store,
    /// Method-call base (`super.m()`).
    CallBase,
    /// Direct `super(...)` call statement form.
    StmtCall,
}

/// `super`-expression validity over the enclosing-function stack:
/// `None` = valid, `Some(doubled)` = invalid (value-position
/// repetition applies in class contexts). See the module doc.
fn super_context_doubled(fns: &[FnCtx], in_class: bool) -> Option<bool> {
    match fns.last() {
        None => {
            if in_class {
                None
            } else {
                Some(false)
            }
        }
        Some(inner) if !inner.is_named => Some(in_class),
        Some(inner) if inner.is_static => Some(in_class),
        Some(_) => {
            if fns.len() >= 2 {
                super_context_doubled(&fns[..fns.len() - 1], in_class).map(|_| false)
            } else if in_class {
                None
            } else {
                Some(false)
            }
        }
    }
}

impl Resolver {
    /// Record the `super`-context uses for one `super` expression.
    pub(crate) fn note_super_expr(&mut self, file: usize, scope: ScopeId, expr: &Expr) {
        if self.super_pos == SuperPos::StmtCall {
            self.note_super_stmt_use(file, scope, expr.span);
            return;
        }
        let in_class = !self.enclosing.is_empty();
        let Some(doubled) = super_context_doubled(&self.fn_ctxs, in_class) else {
            return;
        };
        let count = if doubled && self.super_pos == SuperPos::Value {
            2
        } else {
            1
        };
        for _ in 0..count {
            self.uses.push(Use {
                path: String::new(),
                span: expr.span,
                scope,
                kind: UseKind::SuperExpression,
                receiver: None,
                file,
            });
        }
    }

    /// Record a `super(...)` statement use unless directly in a
    /// constructor body (1007, `FlowAnalyzer.java:5815-5851`).
    pub(crate) fn note_super_stmt_use(&mut self, file: usize, scope: ScopeId, span: Span) {
        let direct_ctor =
            self.fn_ctxs.len() == 1 && self.fn_ctxs.last().is_some_and(|ctx| ctx.is_ctor);
        if !direct_ctor {
            self.uses.push(Use {
                path: String::new(),
                span,
                scope,
                kind: UseKind::SuperStatement,
                receiver: None,
                file,
            });
        }
    }

    /// Collect one `super(...)` statement: context use above,
    /// then plain argument collection.
    pub(crate) fn collect_super_stmt(
        &mut self,
        file: usize,
        scope: ScopeId,
        span: Span,
        args: &[Expr],
    ) {
        self.note_super_stmt_use(file, scope, span);
        for arg in args {
            self.collect_expr(file, scope, arg);
        }
    }

    /// Finish-time push for one recorded super-context use
    /// (driver dispatch; both kinds are FlowAnalyzer-shaped).
    pub(crate) fn push_super_context(&mut self, use_: &Use) {
        let (message, code) = match use_.kind {
            UseKind::SuperStatement => (
                "A super statement can be used only inside class instance constructors.",
                AscCode::InvalidSuperStatement,
            ),
            _ => (
                "A super expression can be used only inside class instance methods.",
                AscCode::InvalidSuperExpression,
            ),
        };
        self.diagnostics.push(super::symbols::Diagnostic {
            path: self.files[use_.file].clone(),
            message: message.to_string(),
            span: use_.span,
            severity: Severity::Error,
            code,
        });
    }
}
