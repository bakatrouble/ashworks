//! Semantics: finish-time expression coercion walk mirroring the
//! `ConstantEvaluator` analyze pass (`As3Compiler.java:789`) over the
//! finished tree: binary-operand coercions to `Number`
//! (`ConstantEvaluator.java:1683-1812`, diagnostic rule in
//! `Context.coerce` at `Context.java:765-789`), assignment and
//! return coercions to the target's declared type, and the
//! `LintEvaluator` Boolean warning (3591, `LintEvaluator.java:
//! 898-902`). Only statically-known value types diagnose; unknown,
//! class-typed, and `*` operands stay silent (open-world rule).

use super::coerce_infer::unwrapped;
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use super::util::position_trailer;
use crate::ast::{Expr, ExprKind, ForInit, SelectorKind, Stmt};
use crate::diag::AscCode;
use crate::lexer::Span;
use crate::type_lattice::is_any;
use std::collections::HashMap;

fn is_numeric(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

fn is_value_type(ty: &str) -> bool {
    matches!(
        ty,
        "int" | "uint" | "Number" | "double" | "decimal" | "String" | "Boolean" | "Object"
    )
}

pub(crate) struct WalkState {
    pub(crate) locals: Vec<HashMap<String, String>>,
    pub(crate) class_stack: Vec<String>,
    pub(crate) class_methods: Vec<HashMap<String, String>>,
    pub(crate) fn_returns: Vec<Option<String>>,
    pub(crate) with_depth: u32,
}

impl Resolver {
    /// Run the coercion walk over every retained program.
    pub(crate) fn check_coercions(&mut self) {
        let programs = std::mem::take(&mut self.programs);
        for (file, program) in programs.iter().enumerate() {
            let mut state = WalkState {
                locals: vec![HashMap::new()],
                class_stack: Vec::new(),
                class_methods: Vec::new(),
                fn_returns: Vec::new(),
                with_depth: 0,
            };
            for pkg in &program.packages {
                for item in &pkg.items {
                    if let crate::ast::PackageItem::Stmt(stmt) = item {
                        self.walk_stmt(file, &mut state, stmt);
                    }
                }
            }
            for stmt in &program.statements {
                self.walk_stmt(file, &mut state, stmt);
            }
        }
        self.programs = programs;
    }

    pub(crate) fn coerce_diag(&mut self, file: usize, expected: &str, actual: &str, span: Span) {
        if is_any(expected) || is_any(actual) || expected == actual {
            return;
        }
        if expected == "Boolean" {
            // `Context.java:767`: everything coerces to Boolean without
            // an error; the Lint pass warns for known non-Boolean,
            // non-Object values (`LintEvaluator.java:898-902`).
            if actual != "Object" && actual != "Null" && (is_value_type(actual) || actual == "void")
            {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: format!(
                        "{actual} used where a Boolean value was expected.  The expression will be type coerced to Boolean."
                    ),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadBoolAssignment,
                });
            }
            return;
        }
        if !is_value_type(expected) || actual == "Null" {
            return;
        }
        if is_numeric(expected) && is_numeric(actual) {
            return;
        }
        let (message, code) = if actual == "Object" {
            (
                format!(
                    "Implicit coercion of a value with static type Object to a possibly unrelated type {expected}.{}",
                    position_trailer(&span),
                ),
                AscCode::ImplicitCoercionToSubtype,
            )
        } else if matches!(actual, "Boolean" | "String" | "void") {
            (
                format!(
                    "Implicit coercion of a value of type {actual} to an unrelated type {expected}.{}",
                    position_trailer(&span),
                ),
                AscCode::ImplicitCoercion,
            )
        } else {
            return;
        };
        self.diagnostics.push(Diagnostic {
            path: self.files[file].clone(),
            message,
            span,
            severity: Severity::Error,
            code,
        });
    }

    pub(crate) fn check_operand_number(&mut self, file: usize, operand: &Expr, state: &WalkState) {
        if state.with_depth > 0 {
            return;
        }
        if let Some(actual) = self.infer_type(operand, state) {
            let span = unwrapped(operand).span;
            self.coerce_diag(file, "Number", &actual, span);
        }
    }

    pub(crate) fn target_type(&self, target: &Expr, state: &WalkState) -> Option<String> {
        match &target.kind {
            ExprKind::Ident(name) => state
                .locals
                .last()
                .and_then(|locals| locals.get(name).cloned())
                .filter(|ty| !is_any(ty))
                .or_else(|| {
                    state
                        .class_stack
                        .last()
                        .and_then(|class| self.member_decl_type(class, name))
                }),
            ExprKind::Member { base, selector } => {
                let SelectorKind::Name(member) = &selector.kind else {
                    return None;
                };
                let base_ty = match &base.kind {
                    ExprKind::This => state.class_stack.last()?.clone(),
                    _ => self.infer_type(base, state)?,
                };
                self.member_decl_type(&base_ty, member)
            }
            ExprKind::Paren(items) if items.len() == 1 => self.target_type(&items[0], state),
            _ => None,
        }
    }
}

pub(crate) fn precollect_vars(stmts: &[Stmt], locals: &mut HashMap<String, String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Var(v) => {
                for b in &v.bindings {
                    if let Some(ty) = &b.ty {
                        locals.insert(b.name.clone(), ty.qualified());
                    }
                }
            }
            Stmt::Block(inner) => precollect_vars(inner, locals),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                precollect_vars(std::slice::from_ref(then_branch), locals);
                if let Some(other) = else_branch {
                    precollect_vars(std::slice::from_ref(other), locals);
                }
            }
            Stmt::Labeled { body, .. }
            | Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::ForIn { body, .. }
            | Stmt::With { body, .. } => {
                precollect_vars(std::slice::from_ref(body), locals);
            }
            Stmt::For { init, body, .. } => {
                if let Some(ForInit::Var(v)) = init {
                    for b in &v.bindings {
                        if let Some(ty) = &b.ty {
                            locals.insert(b.name.clone(), ty.qualified());
                        }
                    }
                }
                precollect_vars(std::slice::from_ref(body), locals);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    precollect_vars(&case.body, locals);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                precollect_vars(std::slice::from_ref(body), locals);
                for catch in catches {
                    if let Some(ty) = &catch.param.ty {
                        locals.insert(catch.param.name.clone(), ty.qualified());
                    }
                    precollect_vars(std::slice::from_ref(&catch.body), locals);
                }
                if let Some(fin) = finally {
                    precollect_vars(std::slice::from_ref(fin), locals);
                }
            }
            _ => {}
        }
    }
}
impl Resolver {
    /// Duplicate error diagnostics raised inside class-member
    /// initializers: the reference evaluates each member initializer
    /// twice (`ConstantEvaluator.java:2636` binding evaluation and
    /// `:3611` instance-initializer evaluation). The binding
    /// evaluation's `IncompatibleDefaultValue` and its paired
    /// instance-init coercion (recorded in `no_dup_spans`) emit once.
    pub(crate) fn duplicate_member_init_diagnostics(&mut self) {
        if self.member_init_ranges.is_empty() {
            return;
        }
        let ranges = self.member_init_ranges.clone();
        let no_dup = self.no_dup_spans.clone();
        let copies: Vec<Diagnostic> = self
            .diagnostics
            .iter()
            .filter(|d| {
                d.severity == Severity::Error
                    && d.code != AscCode::IncompatibleDefaultValue
                    && !no_dup.contains(&d.span)
                    && self
                        .files
                        .iter()
                        .position(|p| p == &d.path)
                        .is_some_and(|file| {
                            ranges.iter().any(|(range_file, start, end)| {
                                *range_file == file
                                    && d.span.offset >= *start
                                    && d.span.offset < *end
                            })
                        })
            })
            .cloned()
            .collect();
        self.diagnostics.extend(copies);
    }
}
