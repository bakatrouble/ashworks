//! Semantics: statement/expression walker driving the coercion
//! checks in `coerce_walk.rs` (binary operands, assignments,
//! returns, non-literal local initializers).

use super::coerce_walk::{WalkState, precollect_vars};
use super::core::Resolver;
use super::symbols::{Diagnostic, Severity};
use crate::type_lattice::is_any;
use asc_parser::ast::{
    ClassDef, Expr, ExprKind, FunctionDef, InterfaceDef, SelectorKind, Stmt, StmtKind,
    TypeExpression, VarDef, XmlPart,
};
use asc_parser::diag::AscCode;
use std::collections::HashMap;

impl Resolver {
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per statement kind mirroring the reference statement walk"
    )]
    pub(crate) fn walk_stmt(&mut self, file: usize, state: &mut WalkState<'_>, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Block(stmts) => {
                for s in stmts {
                    self.walk_stmt(file, state, s);
                }
            }
            StmtKind::Empty
            | StmtKind::Include(_)
            | StmtKind::UsePragma(_)
            | StmtKind::BinaryDef(_)
            | StmtKind::Import(_)
            | StmtKind::UseNamespace { .. }
            | StmtKind::Break { .. }
            | StmtKind::Continue { .. }
            | StmtKind::Error(_) => {}
            StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::DefaultXmlNamespace(e) => {
                self.walk_expr(file, state, e);
            }
            StmtKind::Var(v) => self.walk_var_stmt(file, state, v),
            StmtKind::Function(f) => self.walk_function(file, state, f),
            StmtKind::Class(c) => self.walk_class_stmt(file, state, c),
            StmtKind::Interface(i) => self.walk_interface_stmt(file, state, i),
            StmtKind::If {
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
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.walk_expr(file, state, cond);
                self.walk_stmt(file, state, body);
            }
            StmtKind::For {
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
            StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => self.walk_forin_stmt(file, state, binding, target, body),
            StmtKind::Switch { scrutinee, cases } => {
                self.walk_switch_stmt(file, state, scrutinee, cases);
            }
            StmtKind::Try {
                body,
                catches,
                finally,
            } => self.walk_try_stmt(file, state, body, catches, finally.as_deref()),
            StmtKind::Return { expr, .. } => {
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
                            self.coerce_diag_at(file, expected, &actual, e.span, true, false);
                        }
                    }
                }
            }
            StmtKind::Labeled { body, .. } => self.walk_stmt(file, state, body),
            StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.walk_expr(file, state, a);
                }
            }
            StmtKind::With { target, body } => {
                self.walk_expr(file, state, target);
                state.with_depth += 1;
                self.walk_stmt(file, state, body);
                state.with_depth -= 1;
            }
            StmtKind::NamespaceDef { value, .. } => {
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
                let fresh_new = matches!(init.kind, ExprKind::New { .. });
                self.coerce_diag_at(file, &expected, &actual, init.span, false, fresh_new);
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
            if let StmtKind::Function(f) = &m.kind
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
            if let asc_parser::ast::InterfaceMember::Init(stmts) = m {
                for s in stmts {
                    self.walk_stmt(file, state, s);
                }
            }
        }
        state.class_params.pop();
        state.class_methods.pop();
        state.class_stack.pop();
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
                if *op == asc_parser::ast::AssignOp::Eq
                    && state.with_depth == 0
                    && let Some(expected) = self.target_type(target, state)
                    && let Some(actual) = self.infer_type(value, state)
                {
                    let fresh_new = matches!(value.kind, ExprKind::New { .. });
                    self.coerce_diag_at(file, &expected, &actual, value.span, false, fresh_new);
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
                    asc_parser::ast::BinOp::Mul
                        | asc_parser::ast::BinOp::Div
                        | asc_parser::ast::BinOp::Mod
                        | asc_parser::ast::BinOp::Sub
                        | asc_parser::ast::BinOp::BitOr
                        | asc_parser::ast::BinOp::BitXor
                        | asc_parser::ast::BinOp::BitAnd
                        | asc_parser::ast::BinOp::Shl
                        | asc_parser::ast::BinOp::Shr
                        | asc_parser::ast::BinOp::ShrU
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
