// SPDX-License-Identifier: LGPL-3.0-or-later
//! Child/shape queries over the IR (§2A).

use super::ops::{BinOp, UnOp};

pub use super::query_type::{
    canonical_type_key, canonical_type_key_from_item, return_type_is_type_item, return_type_key,
    return_type_name,
};
use super::{As2ClassMemberKind, Expr, ExprKind, ExprRef};

/// Immediate child expressions in print order.
#[must_use]
pub fn children(expr: &Expr) -> Vec<ExprRef> {
    let mut out: Vec<ExprRef> = Vec::new();
    collect_children_a(&expr.kind, &mut out);
    collect_children_b(&expr.kind, &mut out);
    collect_children_c(&expr.kind, &mut out);
    out
}

fn collect_children_a(kind: &ExprKind, out: &mut Vec<ExprRef>) {
    match kind {
        ExprKind::Paren(inner) => out.push((inner).clone()),
        ExprKind::Pop(Some(r), _) => out.push((r).clone()),
        ExprKind::IncAmt { value, .. } => out.push((value).clone()),
        ExprKind::Local {
            computed: Some(c), ..
        } => out.push((c).clone()),
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            if let Some(s) = scope {
                out.push((s).clone());
            }
            if let Some(o) = slot_object {
                out.push((o).clone());
            }
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            if let Some(b) = base {
                out.push((b).clone());
            }
            if let Some(n) = name {
                out.push((n).clone());
            }
            if let Some(ns) = namespace {
                out.push((ns).clone());
            }
        }
        ExprKind::Index { base, index } => {
            out.push((base).clone());
            out.push((index).clone());
        }
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => {
            // Legacy visit order: receiver, function, args.
            if let Some(r) = receiver {
                out.push((r).clone());
            }
            out.push((callee).clone());
            for arg in args {
                out.push((arg).clone());
            }
        }
        ExprKind::New { callee, args }
        | ExprKind::CallMethod {
            receiver: callee,
            args,
            ..
        } => {
            out.push((callee).clone());
            for arg in args {
                out.push((arg).clone());
            }
        }
        ExprKind::GetDefByName { name, .. } => out.push((name).clone()),
        ExprKind::SuperMember { prefix, name } => {
            if let Some(p) = prefix {
                out.push((p).clone());
            }
            out.push((name).clone());
        }
        _ => {}
    }
}

fn collect_children_b(kind: &ExprKind, out: &mut Vec<ExprRef>) {
    match kind {
        ExprKind::SuperCall { prefix, name, args } => {
            if let Some(p) = prefix {
                out.push((p).clone());
            }
            out.push((name).clone());
            for arg in args {
                out.push((arg).clone());
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            if let Some(p) = prefix {
                out.push((p).clone());
            }
            for arg in args {
                out.push((arg).clone());
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(n) = name {
                out.push((n).clone());
            }
            if let Some(n) = namespace {
                out.push((n).clone());
            }
        }
        ExprKind::FindProperty { name } => out.push((name).clone()),
        ExprKind::Binary { left, right, .. } => {
            out.push((left).clone());
            out.push((right).clone());
        }
        ExprKind::Unary { operand, .. } => out.push((operand).clone()),
        ExprKind::Assign { target, value, .. } => {
            out.push((target).clone());
            if let Some(v) = value {
                out.push((v).clone());
            }
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                out.push((v).clone());
            }
            if let Some(v) = compound_value {
                out.push((v).clone());
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            out.push((cond).clone());
            out.push((then_).clone());
            out.push((else_).clone());
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                out.push((item).clone());
            }
        }
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => {
            out.push((value).clone());
        }
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                out.push(pair.name.clone());
                out.push(pair.value.clone());
            }
        }
        ExprKind::Delete { target } => out.push((target).clone()),
        ExprKind::ApplyType { object, params } => {
            out.push((object).clone());
            for param in params {
                out.push((param).clone());
            }
        }
        ExprKind::Descendants { object, name } => {
            out.push((object).clone());
            out.push((name).clone());
        }
        _ => {}
    }
}

fn collect_children_c(kind: &ExprKind, out: &mut Vec<ExprRef>) {
    match kind {
        ExprKind::Next {
            index,
            obj,
            local_reg,
            ..
        } => {
            out.push((index).clone());
            out.push((obj).clone());
            if let Some(l) = local_reg {
                out.push((l).clone());
            }
        }
        ExprKind::HasNext { obj, index } => {
            if let Some(o) = obj {
                out.push((o).clone());
            }
            if let Some(i) = index {
                out.push((i).clone());
            }
        }
        ExprKind::CheckFilter { object } => out.push((object).clone()),
        ExprKind::Filter { object, predicate } => {
            out.push((object).clone());
            out.push((predicate).clone());
        }
        ExprKind::Temp { value: Some(v), .. } => out.push((v).clone()),
        ExprKind::GetVariable { name, computed } => {
            out.push((name).clone());
            if let Some(c) = computed {
                out.push((c).clone());
            }
        }
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                out.push((v).clone());
            }
            if let Some(v) = compound_value {
                out.push((v).clone());
            }
        }
        ExprKind::As2VarDecl { name, value } => {
            out.push((name).clone());
            if let Some(v) = value {
                out.push((v).clone());
            }
        }
        ExprKind::As2Class {
            name,
            extends,
            implements,
            members,
            ..
        } => {
            out.push((name).clone());
            if let Some(e) = extends {
                out.push((e).clone());
            }
            for i in implements {
                out.push((i).clone());
            }
            for member in members {
                if let As2ClassMemberKind::Function(f) = &member.kind {
                    out.push((f).clone());
                }
            }
        }
        ExprKind::As2Interface { name, supers } => {
            out.push((name).clone());
            for s in supers {
                out.push((s).clone());
            }
        }
        _ => {}
    }
}

/// Whether any child (or the node itself) has a side effect
/// (Java `hasSideEffect` overrides; calls/assignments are
/// hardcoded `true` upstream). Local reads are free even
/// with effectful `computed` (upstream `visit()` skips it).
#[must_use]
pub fn has_side_effect(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::As2Store { .. }
        | ExprKind::As2VarDecl { .. }
        | ExprKind::As2Function { .. }
        | ExprKind::As2Class { .. }
        | ExprKind::As2Interface { .. }
        | ExprKind::As2StrictMode { .. }
        | ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::New { .. }
        | ExprKind::SuperCall { .. }
        | ExprKind::SuperConstruct { .. }
        | ExprKind::Assign { .. }
        | ExprKind::AssignLocal { .. }
        | ExprKind::Delete { .. } => true,
        ExprKind::Lit(_)
        | ExprKind::Local { .. }
        | ExprKind::Global
        | ExprKind::GetLex { .. }
        | ExprKind::This { .. }
        | ExprKind::Slot { .. }
        | ExprKind::FunctionRef { .. }
        | ExprKind::Swap
        | ExprKind::Pop(_, _)
        | ExprKind::FindProperty { .. }
        | ExprKind::Default
        | ExprKind::Empty
        | ExprKind::Opaque { .. } => false,
        _ => children(expr).iter().any(|c| has_side_effect(c)),
    }
}

/// Java `SimpleValue` fold (13 simple types tree-wide:
/// numeric/string/bool/null/undefined literals +
/// `FindProperty`; `BooleanAVM2Item` is not simple in
/// Java and is folded to `Lit::Bool` here — the only
/// consumer is `GetProperty.isCompileTime`, where the
/// distinction is unobservable in the S1 corpus).
#[must_use]
pub fn is_simple(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Lit(_) | ExprKind::FindProperty { .. })
}

/// Boolean negation of an expression (Java `invert`:
/// `Not` unwraps, comparisons invert their operator, and
/// `&&`/`||` swap with inverted operands. Other items wrap
/// in `!` (`EqAVM2Item.java:69`, `NeqAVM2Item.java:69`,
/// `StrictEqAVM2Item.java:72`, `StrictNeqAVM2Item.java:64`,
/// and `Lt`/`Le`/`Gt`/`GeAVM2Item.java:64`).
#[must_use]
pub fn invert(expr: &ExprRef) -> ExprRef {
    match &expr.kind {
        ExprKind::Unary {
            op: UnOp::Not,
            operand,
            ..
        } => operand.clone(),
        ExprKind::Binary {
            op, left, right, ..
        } if matches!(
            op,
            BinOp::Eq
                | BinOp::Neq
                | BinOp::StrictEq
                | BinOp::StrictNeq
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
        ) =>
        {
            let inverted = match op {
                BinOp::Eq => BinOp::Neq,
                BinOp::Neq => BinOp::Eq,
                BinOp::StrictEq => BinOp::StrictNeq,
                BinOp::StrictNeq => BinOp::StrictEq,
                BinOp::Lt => BinOp::Ge,
                BinOp::Le => BinOp::Gt,
                BinOp::Gt => BinOp::Le,
                BinOp::Ge => BinOp::Lt,
                _ => {
                    return Expr::new(ExprKind::Unary {
                        op: UnOp::Not,
                        operand: expr.clone(),
                        ty: None,
                    });
                }
            };
            Expr::new(ExprKind::Binary {
                op: inverted,
                left: left.clone(),
                right: right.clone(),
                coerce_left: None,
                coerce_right: None,
            })
        }
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
            ..
        } => Expr::new(ExprKind::Binary {
            op: BinOp::Or,
            left: invert(left),
            right: invert(right),
            coerce_left: None,
            coerce_right: None,
        }),
        ExprKind::Binary {
            op: BinOp::Or,
            left,
            right,
            ..
        } => Expr::new(ExprKind::Binary {
            op: BinOp::And,
            left: invert(left),
            right: invert(right),
            coerce_left: None,
            coerce_right: None,
        }),
        _ => Expr::new(ExprKind::Unary {
            op: UnOp::Not,
            operand: expr.clone(),
            ty: None,
        }),
    }
}

pub use super::query_call::{call_parts, const_ecma_value};
