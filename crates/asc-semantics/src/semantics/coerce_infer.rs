//! Semantics: static type inference for the coercion walk
//! (`constant` folding shapes mirror `ConstantEvaluator` result
//! typing, `ConstantEvaluator.java:1560-1882`).

use super::coerce_walk::WalkState;
use super::core::Resolver;
use crate::type_lattice::is_any;
use ash_asc_parser::ast::{BinOp, Expr, ExprKind, SelectorKind, TypeRef};

fn is_numeric(ty: &str) -> bool {
    matches!(ty, "int" | "uint" | "Number" | "double" | "decimal")
}

/// Compile-time-constant shape for the `ConstantEvaluator` folding
/// rule: literal operands fold through `computeBinaryExpr`
/// (`ConstantEvaluator.java:2098-2100` default branch yields the
/// no-type prototype), so a comparison of two literals types as `*`
/// when fed into an outer operator — reference-verified
/// (`true & (false < true)` errors only on the left operand, while
/// `true & b < c` with variables errors on both).
pub(crate) fn const_folded(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::Str(_) | ExprKind::Null => true,
        ExprKind::Paren(items) if items.len() == 1 => const_folded(&items[0]),
        ExprKind::Box(inner) | ExprKind::ToObject(inner) => const_folded(inner),
        ExprKind::Unary { operand, .. } => const_folded(operand),
        ExprKind::Binary { left, right, .. } => const_folded(left) && const_folded(right),
        _ => false,
    }
}

pub(crate) fn unwrapped(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Paren(items) if items.len() == 1 => unwrapped(&items[0]),
        _ => expr,
    }
}

impl Resolver {
    pub(crate) fn infer_type(&self, expr: &Expr, state: &WalkState<'_>) -> Option<String> {
        match &expr.kind {
            ExprKind::Str(_) => Some("String".to_string()),
            ExprKind::Number(text) => Some(
                if text.bytes().any(|b| b == b'.' || b == b'e' || b == b'E') {
                    "Number"
                } else {
                    "int"
                }
                .to_string(),
            ),
            ExprKind::Null => Some("Null".to_string()),
            ExprKind::This => state.class_stack.last().cloned(),
            ExprKind::Ident(name) => state
                .locals
                .last()
                .and_then(|locals| locals.get(name.as_str()).cloned())
                .filter(|ty| !is_any(ty))
                .or_else(|| {
                    state
                        .class_stack
                        .last()
                        .and_then(|class| self.member_decl_type(class, *name))
                        .map(|t| t.head())
                }),
            ExprKind::Paren(items) if items.len() == 1 => self.infer_type(&items[0], state),
            ExprKind::Box(inner) | ExprKind::ToObject(inner) => self.infer_type(inner, state),
            ExprKind::Coerce {
                expr: inner,
                target,
            } => {
                if target.is_any() {
                    self.infer_type(inner, state)
                } else {
                    Some(target.qualified())
                }
            }
            ExprKind::Member { base, selector } => {
                let SelectorKind::Name(member) = &selector.kind else {
                    return None;
                };
                let base_ty = match &base.kind {
                    ExprKind::This => state.class_stack.last()?.clone(),
                    _ => self.infer_type(base, state)?,
                };
                self.member_decl_type(&base_ty, *member).map(|t| t.head())
            }
            ExprKind::Call { callee, .. } => match &callee.kind {
                // Same-class bare calls carry their declared return
                // type (`void` included: reference-verified for
                // `g() & 1` with `g():void`).
                ExprKind::Ident(name) => state
                    .class_methods
                    .last()
                    .and_then(|methods| methods.get(name.as_str()).cloned())
                    .filter(|ty| !is_any(ty)),
                _ => None,
            },
            ExprKind::New { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => Some(name.to_string()),
                // `new Vector.<T>(…)`: the apply-type factory's
                // products type as the templatized Vector spelled
                // with its element type (bare `new Vector(…)` stays
                // `Vector` via the arm above).
                ExprKind::Member { base, selector } => match &selector.kind {
                    SelectorKind::ApplyType(types) => {
                        let head = match &base.kind {
                            ExprKind::Ident(name) => name.to_string(),
                            _ => return None,
                        };
                        let args: Vec<String> = types.iter().map(TypeRef::qualified).collect();
                        Some(format!("{head}.<{}>", args.join(", ")))
                    }
                    _ => None,
                },
                _ => None,
            },
            ExprKind::Array(_) => Some("Array".to_string()),
            ExprKind::Object(_) => Some("Object".to_string()),
            ExprKind::Function(_) => Some("Function".to_string()),
            ExprKind::Unary { op, operand } => match op {
                ash_asc_parser::ast::UnOp::Not => Some("Boolean".to_string()),
                ash_asc_parser::ast::UnOp::Typeof => Some("String".to_string()),
                _ => {
                    let inner = self.infer_type(operand, state)?;
                    is_numeric(&inner).then_some(inner)
                }
            },
            ExprKind::Binary { op, left, right } => self.infer_binary(*op, left, right, state),
            ExprKind::Conditional {
                then_branch,
                else_branch,
                ..
            } => {
                let then_ty = self.infer_type(then_branch, state);
                let else_ty = self.infer_type(else_branch, state);
                (then_ty == else_ty).then_some(then_ty).flatten()
            }
            ExprKind::Assign { value, .. } => self.infer_type(value, state),
            ExprKind::As { ty, .. } => Some(ty.qualified()),
            ExprKind::Bool(_) | ExprKind::Is { .. } | ExprKind::InstanceOf { .. } => {
                Some("Boolean".to_string())
            }
            _ => None,
        }
    }

    pub(crate) fn infer_binary(
        &self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        state: &WalkState<'_>,
    ) -> Option<String> {
        let both_const = const_folded(left) && const_folded(right);
        match op {
            BinOp::Lt
            | BinOp::LtEq
            | BinOp::Gt
            | BinOp::GtEq
            | BinOp::EqEq
            | BinOp::BangEq
            | BinOp::EqEqEq
            | BinOp::BangEqEq
            | BinOp::In => {
                if both_const {
                    None
                } else {
                    Some("Boolean".to_string())
                }
            }
            BinOp::And | BinOp::Or | BinOp::NullCoalesce => {
                let lt = self.infer_type(left, state);
                let rt = self.infer_type(right, state);
                (lt == rt).then_some(lt).flatten()
            }
            BinOp::Add => {
                if both_const {
                    let lt = self.infer_type(left, state);
                    let rt = self.infer_type(right, state);
                    return match (&lt, &rt) {
                        (Some(a), Some(b)) if is_numeric(a) && is_numeric(b) => {
                            Some("Number".to_string())
                        }
                        _ => None,
                    };
                }
                let lt = self.infer_type(left, state);
                let rt = self.infer_type(right, state);
                if lt.as_deref() == Some("String") || rt.as_deref() == Some("String") {
                    Some("String".to_string())
                } else if lt.as_ref().is_some_and(|t| is_numeric(t))
                    && rt.as_ref().is_some_and(|t| is_numeric(t))
                {
                    Some("Number".to_string())
                } else {
                    None
                }
            }
            BinOp::Mul
            | BinOp::Div
            | BinOp::Mod
            | BinOp::Sub
            | BinOp::BitOr
            | BinOp::BitXor
            | BinOp::BitAnd
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::ShrU => Some("Number".to_string()),
        }
    }
}
