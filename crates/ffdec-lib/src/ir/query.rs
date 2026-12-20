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
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::match_same_arms,
    reason = "exhaustive child table (symmetric optional-child arms)"
)]
pub fn children(expr: &Expr) -> Vec<ExprRef> {
    let mut out: Vec<ExprRef> = Vec::new();
    let mut push = |slot: &ExprRef| out.push(slot.clone());
    match &expr.kind {
        ExprKind::Lit(_)
        | ExprKind::Global
        | ExprKind::Default
        | ExprKind::Exception { .. }
        | ExprKind::Opaque { .. }
        | ExprKind::Empty
        | ExprKind::Swap
        | ExprKind::This { .. }
        | ExprKind::GetLex { .. }
        | ExprKind::FunctionRef { .. } => {}
        ExprKind::Paren(inner) => push(inner),
        ExprKind::Pop(resolved, _) => {
            if let Some(r) = resolved {
                push(r);
            }
        }
        ExprKind::IncAmt { value, .. } => push(value),
        ExprKind::Local { computed, .. } => {
            if let Some(c) = computed {
                push(c);
            }
        }
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            if let Some(s) = scope {
                push(s);
            }
            if let Some(o) = slot_object {
                push(o);
            }
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            if let Some(b) = base {
                push(b);
            }
            if let Some(n) = name {
                push(n);
            }
            if let Some(ns) = namespace {
                push(ns);
            }
        }
        ExprKind::Index { base, index } => {
            push(base);
            push(index);
        }
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => {
            // Legacy visit order: receiver, function, args.
            if let Some(r) = receiver {
                push(r);
            }
            push(callee);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::New { callee, args }
        | ExprKind::CallMethod {
            receiver: callee,
            args,
            ..
        } => {
            push(callee);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::GetDefByName { name, .. } => push(name),
        ExprKind::SuperMember { prefix, name } => {
            if let Some(p) = prefix {
                push(p);
            }
            push(name);
        }
        ExprKind::SuperCall { prefix, name, args } => {
            if let Some(p) = prefix {
                push(p);
            }
            push(name);
            for arg in args {
                push(arg);
            }
        }
        ExprKind::SuperConstruct { prefix, args } => {
            if let Some(p) = prefix {
                push(p);
            }
            for arg in args {
                push(arg);
            }
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(n) = name {
                push(n);
            }
            if let Some(n) = namespace {
                push(n);
            }
        }
        ExprKind::FindProperty { name } => push(name),
        ExprKind::Binary { left, right, .. } => {
            push(left);
            push(right);
        }
        ExprKind::Unary { operand, .. } => push(operand),
        ExprKind::Assign { target, value, .. } => {
            push(target);
            if let Some(v) = value {
                push(v);
            }
        }
        ExprKind::AssignLocal {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                push(v);
            }
            if let Some(v) = compound_value {
                push(v);
            }
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            push(cond);
            push(then_);
            push(else_);
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                push(item);
            }
        }
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => push(value),
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                push(&pair.name);
                push(&pair.value);
            }
        }
        ExprKind::Delete { target } => push(target),
        ExprKind::ApplyType { object, params } => {
            push(object);
            for param in params {
                push(param);
            }
        }
        ExprKind::Descendants { object, name } => {
            push(object);
            push(name);
        }
        ExprKind::Next {
            index,
            obj,
            local_reg,
            ..
        } => {
            push(index);
            push(obj);
            if let Some(l) = local_reg {
                push(l);
            }
        }
        ExprKind::HasNext { obj, index } => {
            if let Some(o) = obj {
                push(o);
            }
            if let Some(i) = index {
                push(i);
            }
        }
        ExprKind::CheckFilter { object } => push(object),
        ExprKind::Filter { object, predicate } => {
            push(object);
            push(predicate);
        }
        ExprKind::Temp { value, .. } => {
            if let Some(v) = value {
                push(v);
            }
        }
        ExprKind::GetVariable { name, computed } => {
            push(name);
            if let Some(c) = computed {
                push(c);
            }
        }
        ExprKind::As2Store {
            value,
            compound_value,
            ..
        } => {
            if let Some(v) = value {
                push(v);
            }
            if let Some(v) = compound_value {
                push(v);
            }
        }
        ExprKind::As2VarDecl { name, value } => {
            push(name);
            if let Some(v) = value {
                push(v);
            }
        }
        ExprKind::As2Function { .. } | ExprKind::As2StrictMode { .. } => {}
        ExprKind::As2Class {
            name,
            extends,
            implements,
            members,
            ..
        } => {
            push(name);
            if let Some(e) = extends {
                push(e);
            }
            for i in implements {
                push(i);
            }
            for member in members {
                if let As2ClassMemberKind::Function(f) = &member.kind {
                    push(f);
                }
            }
        }
        ExprKind::As2Interface { name, supers } => {
            push(name);
            for s in supers {
                push(s);
            }
        }
    }
    out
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
                _ => unreachable!(),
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
