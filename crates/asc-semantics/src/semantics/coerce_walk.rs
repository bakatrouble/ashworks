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
use crate::type_lattice::is_any;
use crate::typed::{ClassCatalog, ClassView};
use asc_parser::ast::{Expr, ExprKind, ForInit, SelectorKind, Stmt, StmtKind};
use asc_parser::diag::AscCode;
use asc_parser::lexer::Span;
use std::collections::HashMap;

fn is_numeric(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

/// Whether `expr` is a negative number literal (`-1`, `-(1)`; the
/// Lint `NegativeUintLiteral` shape, `LintEvaluator.java:1307,1638`).
pub(crate) fn is_negative_number_literal(expr: &Expr) -> bool {
    let expr = unwrapped(expr);
    match &expr.kind {
        ExprKind::Unary {
            op: asc_parser::ast::UnOp::Neg,
            operand,
        } => matches!(unwrapped(operand).kind, ExprKind::Number(_)),
        ExprKind::Number(text) => text.starts_with('-'),
        _ => false,
    }
}

fn is_value_type(ty: &str) -> bool {
    matches!(
        ty,
        "int" | "uint" | "Number" | "double" | "decimal" | "String" | "Boolean" | "Object"
    )
}

use super::vector_coerce::vector_widening;

pub(crate) struct WalkState<'c> {
    /// Cross-unit class catalog for method-signature lookups
    /// (argument-coercion expected types).
    pub(crate) classes: Option<&'c dyn ClassCatalog>,
    pub(crate) locals: Vec<HashMap<String, String>>,
    pub(crate) class_stack: Vec<String>,
    pub(crate) class_methods: Vec<HashMap<String, String>>,
    /// Own-class method parameter types (printed forms), parallel to
    /// `class_methods` (argument-coercion expected types).
    pub(crate) class_params: Vec<HashMap<String, Vec<String>>>,
    pub(crate) fn_returns: Vec<Option<String>>,
    pub(crate) with_depth: u32,
    /// Package of the items currently walked (class-view hints).
    pub(crate) current_package: String,
    /// Package-level function signatures by bare name, from every
    /// retained program (`ArgumentListNode` expected types for
    /// top-level callees).
    pub(crate) top_funcs: HashMap<String, Vec<String>>,
    /// Transient class-view caches threaded through per-lookup
    /// `Provider` constructions (see `coerce_args.rs`).
    pub(crate) view_cache: HashMap<String, Option<ClassView>>,
    pub(crate) walker_cache: HashMap<String, Vec<String>>,
    pub(crate) alias_cache:
        HashMap<(String, String, String, super::inherit_provider::AccessKind), Option<String>>,
}

impl Resolver {
    /// Run the coercion walk over every retained program.
    pub(crate) fn check_coercions(&mut self, classes: Option<&dyn ClassCatalog>) {
        // Package-level function signatures across the retained
        // programs (bare-call argument expected types).
        let mut top_funcs: HashMap<String, Vec<String>> = HashMap::new();
        let param_types = |f: &asc_parser::ast::FunctionDef| {
            super::inherit_provider::sig_param_types(&f.sig.params)
        };
        for program in &self.programs {
            for pkg in &program.packages {
                for item in &pkg.items {
                    if let asc_parser::ast::PackageItem::Stmt(stmt) = item
                        && let StmtKind::Function(f) = &stmt.kind
                        && let Some(name) = &f.name
                    {
                        top_funcs
                            .entry(name.clone())
                            .or_insert_with(|| param_types(f));
                    }
                }
            }
            for stmt in &program.statements {
                if let StmtKind::Function(f) = &stmt.kind
                    && let Some(name) = &f.name
                {
                    top_funcs
                        .entry(name.clone())
                        .or_insert_with(|| param_types(f));
                }
            }
        }
        let programs = std::mem::take(&mut self.programs);
        for (file, program) in programs.iter().enumerate() {
            let mut state = WalkState {
                classes,
                locals: vec![HashMap::new()],
                class_stack: Vec::new(),
                class_methods: Vec::new(),
                class_params: Vec::new(),
                fn_returns: Vec::new(),
                with_depth: 0,
                current_package: String::new(),
                top_funcs: top_funcs.clone(),
                view_cache: HashMap::new(),
                walker_cache: HashMap::new(),
                alias_cache: HashMap::new(),
            };
            for pkg in &program.packages {
                state.current_package = pkg.name.clone().unwrap_or_default();
                for item in &pkg.items {
                    if let asc_parser::ast::PackageItem::Stmt(stmt) = item {
                        self.walk_stmt(file, &mut state, stmt);
                    }
                }
            }
            state.current_package.clear();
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
        // Vector-family pairings (`vector_target_diag`).
        if let Some((body, subtype)) = super::vector_coerce::vector_target_diag(expected, actual) {
            // `Context.coerce` compatibility errors fire only under
            // static semantics (`Context.java:765`, gated on
            // `useStaticSemantics()` from `compiler.strict`,
            // `SymbolTable.java:224`): `-strict=false` accepts.
            if self.strict {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: format!("{body}.{}", position_trailer(&span)),
                    span,
                    severity: Severity::Error,
                    code: if subtype {
                        AscCode::ImplicitCoercionToSubtype
                    } else {
                        AscCode::ImplicitCoercion
                    },
                });
            }
            return;
        }
        if !is_value_type(expected) || actual == "Null" {
            return;
        }
        if expected == "Object" {
            // Everything includes into Object silently
            // (`ObjectValue` base chain, `Context.java:765-789`).
            return;
        }
        if is_numeric(expected) && is_numeric(actual) {
            return;
        }
        if !self.strict {
            // `-strict=false`: `Context.coerce` skips the
            // compatibility check entirely (`Context.java:765`).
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
        } else if matches!(actual, "Boolean" | "String" | "void")
            || (expected == "String" && is_numeric(actual))
        {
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

    /// Null-aware coercion for assignment/return/variable-init sites:
    /// `Context.coerce` accepts `null` everywhere
    /// (`Context.java:765-789`), so the only diagnostics are the Lint
    /// family — `BadNullAssignment` (1103) into numeric/Boolean
    /// slots, except at a Boolean return where the Lint return check
    /// fires `BadBoolAssignment` first with the capitalized type name
    /// (`LintEvaluator.java:1651-1657` vs `:890-902`).
    pub(crate) fn coerce_diag_at(
        &mut self,
        file: usize,
        expected: &str,
        actual: &str,
        span: Span,
        at_return: bool,
        fresh_new: bool,
    ) {
        if actual == "Null" {
            // The Lint return check captures `uint` in its
            // negative-literal branch first (`LintEvaluator.java:
            // 1638-1644` else-if chain): a `null` return into `uint`
            // stays silent (reference-verified).
            if at_return && expected == "uint" {
                return;
            }
            if at_return && expected == "Boolean" {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: "Null used where a Boolean value was expected.  The expression will be type coerced to Boolean.".to_string(),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadBoolAssignment,
                });
            } else if is_numeric(expected) || expected == "Boolean" {
                self.diagnostics.push(Diagnostic {
                    path: self.files[file].clone(),
                    message: format!("null used where a {expected} value was expected."),
                    span,
                    severity: Severity::Warning,
                    code: AscCode::BadNullAssignment,
                });
            }
            return;
        }
        // Return-site Vector widening (`Vector.<T>` → `Vector.<*>` /
        // bare `Vector` and back) reaches the `Context.java:770-775`
        // carve-out and stays silent; every other Vector-family
        // pairing falls to the unrelated-type error in `coerce_diag`.
        // Reference probes: return widening accepted,
        // initializer/assignment/argument widening of typed
        // variables rejected, while a fresh `new Vector.<T>(…)`
        // actual widens into bare/untyped targets everywhere (its
        // widened type chain reaches the untemplatized `Vector`,
        // `Context.java:770` + `TypeValue.java:206-215`).
        if (at_return || fresh_new) && vector_widening(expected, actual) {
            return;
        }
        self.coerce_diag(file, expected, actual, span);
    }

    pub(crate) fn check_operand_number(
        &mut self,
        file: usize,
        operand: &Expr,
        state: &WalkState<'_>,
    ) {
        if state.with_depth > 0 {
            return;
        }
        if let Some(actual) = self.infer_type(operand, state) {
            let span = unwrapped(operand).span;
            self.coerce_diag(file, "Number", &actual, span);
        }
    }

    pub(crate) fn target_type(&self, target: &Expr, state: &WalkState<'_>) -> Option<String> {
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
        match &stmt.kind {
            StmtKind::Var(v) => {
                for b in &v.bindings {
                    if let Some(ty) = &b.ty {
                        locals.insert(b.name.clone(), ty.qualified());
                    }
                }
            }
            StmtKind::Block(inner) => precollect_vars(inner, locals),
            StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                precollect_vars(std::slice::from_ref(then_branch), locals);
                if let Some(other) = else_branch {
                    precollect_vars(std::slice::from_ref(other), locals);
                }
            }
            StmtKind::Labeled { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::ForIn { body, .. }
            | StmtKind::With { body, .. } => {
                precollect_vars(std::slice::from_ref(body), locals);
            }
            StmtKind::For { init, body, .. } => {
                if let Some(ForInit::Var(v)) = init {
                    for b in &v.bindings {
                        if let Some(ty) = &b.ty {
                            locals.insert(b.name.clone(), ty.qualified());
                        }
                    }
                }
                precollect_vars(std::slice::from_ref(body), locals);
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    precollect_vars(&case.body, locals);
                }
            }
            StmtKind::Try {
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
