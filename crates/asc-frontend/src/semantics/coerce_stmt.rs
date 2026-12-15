//! Semantics: statement/expression walker driving the coercion
//! checks in `coerce_walk.rs` (binary operands, assignments,
//! returns, non-literal local initializers).

use super::coerce_walk::{WalkState, precollect_vars};
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use crate::ast::{
    Case, Catch, ClassDef, Expr, ExprKind, ForInBinding, ForInit, FunctionDef, InterfaceDef,
    SelectorKind, Stmt, TypeExpression, VarDef, XmlPart,
};
use crate::diag::AscCode;
use crate::type_lattice::is_any;
use std::collections::HashMap;

impl Resolver {
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per statement kind mirroring the reference statement walk"
    )]
    pub(crate) fn walk_stmt(&mut self, file: usize, state: &mut WalkState<'_>, stmt: &Stmt) {
        match stmt {
            Stmt::Block(stmts) => {
                for s in stmts {
                    self.walk_stmt(file, state, s);
                }
            }
            Stmt::Empty
            | Stmt::Include(_)
            | Stmt::UsePragma(_)
            | Stmt::BinaryDef(_)
            | Stmt::Import(_)
            | Stmt::UseNamespace { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Error(_) => {}
            Stmt::Expr(e) | Stmt::Throw(e) | Stmt::DefaultXmlNamespace(e) => {
                self.walk_expr(file, state, e);
            }
            Stmt::Var(v) => self.walk_var_stmt(file, state, v),
            Stmt::Function(f) => self.walk_function(file, state, f),
            Stmt::Class(c) => self.walk_class_stmt(file, state, c),
            Stmt::Interface(i) => self.walk_interface_stmt(file, state, i),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(file, state, cond);
                self.walk_stmt(file, state, then_branch);
                if let Some(other) = else_branch {
                    self.walk_stmt(file, state, other);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.walk_expr(file, state, cond);
                self.walk_stmt(file, state, body);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => self.walk_for_stmt(
                file,
                state,
                init.as_ref(),
                cond.as_ref(),
                step.as_ref(),
                body,
            ),
            Stmt::ForIn {
                binding,
                target,
                body,
                ..
            } => self.walk_forin_stmt(file, state, binding, target, body),
            Stmt::Switch { scrutinee, cases } => {
                self.walk_switch_stmt(file, state, scrutinee, cases);
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => self.walk_try_stmt(file, state, body, catches, finally.as_deref()),
            Stmt::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.walk_expr(file, state, e);
                    if state.with_depth == 0
                        && let Some(Some(expected)) = state.fn_returns.last()
                        && !is_any(expected)
                        && expected != "void"
                    {
                        // Negative literal into `uint`: the Lint
                        // return check's uint branch
                        // (`LintEvaluator.java:1638-1644`).
                        if expected == "uint" && super::coerce_walk::is_negative_number_literal(e) {
                            self.diagnostics.push(Diagnostic {
                                path: self.files[file].clone(),
                                message: "Negative value used where a uint (non-negative) value is expected.".to_string(),
                                span: e.span,
                                severity: Severity::Warning,
                                code: AscCode::NegativeUintLiteral,
                            });
                        } else if let Some(actual) = self.infer_type(e, state) {
                            self.coerce_diag_at(file, expected, &actual, e.span, true);
                        }
                    }
                }
            }
            Stmt::Labeled { body, .. } => self.walk_stmt(file, state, body),
            Stmt::SuperCall { args, .. } => {
                for a in args {
                    self.walk_expr(file, state, a);
                }
            }
            Stmt::With { target, body } => {
                self.walk_expr(file, state, target);
                state.with_depth += 1;
                self.walk_stmt(file, state, body);
                state.with_depth -= 1;
            }
            Stmt::NamespaceDef { value, .. } => {
                if let Some(v) = value {
                    self.walk_expr(file, state, v);
                }
            }
        }
    }

    fn walk_var_stmt(&mut self, file: usize, state: &mut WalkState<'_>, v: &VarDef) {
        for b in &v.bindings {
            let Some(init) = &b.init else { continue };
            self.walk_expr(file, state, init);
            // Non-literal initializers coerce to the declared type
            // (`ConstantEvaluator` variable-binding evaluation for
            // locals; the instance-initializer evaluation at
            // `ConstantEvaluator.java:3611` for class members).
            // Literal initializers (including `null`) are diagnosed
            // at collection (`check_implicit_coercion`). A class
            // member's outer coercion fires only in the
            // instance-initializer evaluation — the binding
            // evaluation's `checkDefaultValue` takes constants
            // only — so its span joins `no_dup_spans`: the
            // member-init duplication pass must not copy it.
            let in_class = !state.class_stack.is_empty() && state.fn_returns.is_empty();
            let literal = matches!(
                init.kind,
                ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Number(_) | ExprKind::Null
            );
            if literal || state.with_depth > 0 {
                continue;
            }
            if let Some(ty) = &b.ty
                && let Some(actual) = self.infer_type(init, state)
            {
                let expected = ty.qualified();
                let before = self.diagnostics.len();
                self.coerce_diag_at(file, &expected, &actual, init.span, false);
                if in_class && self.diagnostics.len() > before {
                    self.no_dup_spans.push(init.span);
                }
            }
        }
    }

    fn walk_class_stmt(&mut self, file: usize, state: &mut WalkState<'_>, c: &ClassDef) {
        state.class_stack.push(c.name.clone());
        let mut methods: HashMap<String, String> = HashMap::new();
        let mut params: HashMap<String, Vec<String>> = HashMap::new();
        for m in &c.members {
            if let Stmt::Function(f) = m
                && let Some(name) = &f.name
            {
                let ret = f
                    .sig
                    .return_type
                    .as_ref()
                    .map_or_else(|| "*".to_string(), TypeExpression::qualified);
                methods.insert(name.clone(), ret);
                params.insert(
                    name.clone(),
                    super::inherit_provider::sig_param_types(&f.sig.params),
                );
            }
        }
        state.class_methods.push(methods);
        state.class_params.push(params);
        for m in &c.members {
            self.walk_stmt(file, state, m);
        }
        state.class_params.pop();
        state.class_methods.pop();
        state.class_stack.pop();
    }

    fn walk_interface_stmt(&mut self, file: usize, state: &mut WalkState<'_>, i: &InterfaceDef) {
        state.class_stack.push(i.name.clone());
        state.class_methods.push(HashMap::new());
        state.class_params.push(HashMap::new());
        for m in &i.members {
            if let crate::ast::InterfaceMember::Init(stmts) = m {
                for s in stmts {
                    self.walk_stmt(file, state, s);
                }
            }
        }
        state.class_params.pop();
        state.class_methods.pop();
        state.class_stack.pop();
    }

    fn walk_for_stmt(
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
                let fake = Stmt::Var(v.clone());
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

    fn walk_forin_stmt(
        &mut self,
        file: usize,
        state: &mut WalkState<'_>,
        binding: &ForInBinding,
        target: &Expr,
        body: &Stmt,
    ) {
        match binding {
            ForInBinding::Var(v) => {
                let fake = Stmt::Var(v.clone());
                self.walk_stmt(file, state, &fake);
            }
            ForInBinding::Expr(e) => self.walk_expr(file, state, e),
        }
        self.walk_expr(file, state, target);
        self.walk_stmt(file, state, body);
    }

    fn walk_try_stmt(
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

    fn walk_switch_stmt(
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

    fn walk_function(&mut self, file: usize, state: &mut WalkState<'_>, f: &FunctionDef) {
        let mut locals: HashMap<String, String> = HashMap::new();
        for p in &f.sig.params {
            if let Some(ty) = &p.ty {
                locals.insert(p.name.clone(), ty.qualified());
            }
        }
        if let Some(body) = &f.body {
            precollect_vars(body, &mut locals);
        }
        state.locals.push(locals);
        state
            .fn_returns
            .push(f.sig.return_type.as_ref().map(TypeExpression::qualified));
        for p in &f.sig.params {
            if let Some(default) = &p.default {
                self.walk_expr(file, state, default);
            }
        }
        if let Some(body) = &f.body {
            for s in body {
                self.walk_stmt(file, state, s);
            }
        }
        state.fn_returns.pop();
        state.locals.pop();
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one arm per expression kind mirroring the ConstantEvaluator walk"
    )]
    pub(crate) fn walk_expr(&mut self, file: usize, state: &mut WalkState<'_>, expr: &Expr) {
        match &expr.kind {
            ExprKind::Null
            | ExprKind::Bool(_)
            | ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Regex { .. }
            | ExprKind::Error(_)
            | ExprKind::This
            | ExprKind::Super
            | ExprKind::Ident(_)
            | ExprKind::Qualified(_) => {}
            ExprKind::Xml { parts, .. } => {
                for part in parts {
                    if let XmlPart::Expr(inner) = part {
                        self.walk_expr(file, state, inner);
                    }
                }
            }
            ExprKind::Vector { items, .. } | ExprKind::Paren(items) | ExprKind::Array(items) => {
                for item in items {
                    self.walk_expr(file, state, item);
                }
            }
            ExprKind::Box(inner)
            | ExprKind::ToObject(inner)
            | ExprKind::Delete(inner)
            | ExprKind::Void(inner)
            | ExprKind::Unary { operand: inner, .. }
            | ExprKind::Coerce { expr: inner, .. } => self.walk_expr(file, state, inner),
            ExprKind::Iterator(it) => {
                self.walk_expr(file, state, &it.object);
                self.walk_expr(file, state, &it.index);
            }
            ExprKind::Object(fields) => {
                for (_, value) in fields {
                    self.walk_expr(file, state, value);
                }
            }
            ExprKind::Function(f) => self.walk_function(file, state, f),
            ExprKind::Member { base, selector } => {
                self.walk_expr(file, state, base);
                let SelectorKind::Computed(inner) = &selector.kind else {
                    return;
                };
                self.walk_expr(file, state, inner);
            }
            ExprKind::Call { callee, args } => {
                self.walk_expr(file, state, callee);
                for arg in args {
                    self.walk_expr(file, state, arg);
                }
                self.check_call_args(file, state, callee, args, false);
            }
            ExprKind::New { callee, args } => {
                self.walk_expr(file, state, callee);
                for arg in args {
                    self.walk_expr(file, state, arg);
                }
                self.check_call_args(file, state, callee, args, true);
            }
            ExprKind::Assign { target, value, op } => {
                self.walk_expr(file, state, target);
                self.walk_expr(file, state, value);
                if *op == crate::ast::AssignOp::Eq
                    && state.with_depth == 0
                    && let Some(expected) = self.target_type(target, state)
                    && let Some(actual) = self.infer_type(value, state)
                {
                    self.coerce_diag_at(file, &expected, &actual, value.span, false);
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.walk_expr(file, state, left);
                self.walk_expr(file, state, right);
                self.check_comparison_null(file, state, *op, left, right, expr.span);
                // `ConstantEvaluator` pre-coerces both operands to the
                // numeric type for arithmetic/bitwise/shift operators
                // (`ConstantEvaluator.java:1683-1812`); `+` and the
                // comparisons/logical operators do not.
                if matches!(
                    op,
                    crate::ast::BinOp::Mul
                        | crate::ast::BinOp::Div
                        | crate::ast::BinOp::Mod
                        | crate::ast::BinOp::Sub
                        | crate::ast::BinOp::BitOr
                        | crate::ast::BinOp::BitXor
                        | crate::ast::BinOp::BitAnd
                        | crate::ast::BinOp::Shl
                        | crate::ast::BinOp::Shr
                        | crate::ast::BinOp::ShrU
                ) {
                    self.check_operand_number(file, left, state);
                    self.check_operand_number(file, right, state);
                }
            }
            ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(file, state, cond);
                self.walk_expr(file, state, then_branch);
                self.walk_expr(file, state, else_branch);
            }
            ExprKind::As { value, .. }
            | ExprKind::Is { value, .. }
            | ExprKind::InstanceOf { value, .. } => self.walk_expr(file, state, value),
        }
    }
}
