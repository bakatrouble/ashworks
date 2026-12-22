// SPDX-License-Identifier: LGPL-3.0-or-later
//! Deep next-item search for the enumeration re-check
//! (D3; split of `final_process_avm2_enum.rs`
//! for the layout limit): Java visitor branch of
//! `checkEnumerationLoop` marking `localReg` on the
//! first matching next item.

use std::rc::Rc;

use super::cond_tails_check::is_block_stmt;
use super::final_process_avm2_equal::expr_value_equals;
use super::{ExprKind, ExprRef, Stmt};

/// Deep search assigning `local_reg` on the first matching
/// next item (Java visitor branch). Returns is-value.
pub(super) fn find_and_mark_next_stmt(
    stmt: &mut Stmt,
    hn_obj: &ExprRef,
    hn_index: &ExprRef,
) -> Option<bool> {
    match stmt {
        Stmt::Expr(e) => find_and_mark_next_expr(e, hn_obj, hn_index),
        Stmt::If {
            cond, then_, els, ..
        } => {
            if let Some(found) = find_and_mark_next_expr(cond, hn_obj, hn_index) {
                return Some(found);
            }
            for sub in then_.iter_mut().chain(els.iter_mut()) {
                if let Some(found) = find_and_mark_next_stmt(sub, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        Stmt::AssignLocal { value: Some(v), .. } => find_and_mark_next_expr(v, hn_obj, hn_index),
        _ if is_block_stmt(stmt) => {
            for sub in stmt.subs_mut() {
                for item in sub.iter_mut() {
                    if let Some(found) = find_and_mark_next_stmt(item, hn_obj, hn_index) {
                        return Some(found);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn find_and_mark_next_expr(
    expr: &mut ExprRef,
    hn_obj: &ExprRef,
    hn_index: &ExprRef,
) -> Option<bool> {
    let this = Rc::make_mut(expr);
    match &mut this.kind {
        ExprKind::Next {
            value,
            obj,
            index,
            local_reg,
        } => {
            if expr_value_equals(obj, hn_obj) && expr_value_equals(index, hn_index) {
                *local_reg = Some(hn_index.clone());
                Some(*value)
            } else {
                None
            }
        }
        ExprKind::Comma(items) | ExprKind::ArrayLit(items) => {
            for item in items {
                if let Some(found) = find_and_mark_next_expr(item, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::Coerce { value, .. } | ExprKind::Convert { value, .. } => {
            find_and_mark_next_expr(value, hn_obj, hn_index)
        }
        ExprKind::Binary { left, right, .. } => {
            if let Some(found) = find_and_mark_next_expr(left, hn_obj, hn_index) {
                return Some(found);
            }
            find_and_mark_next_expr(right, hn_obj, hn_index)
        }
        ExprKind::Unary { operand, .. } => find_and_mark_next_expr(operand, hn_obj, hn_index),
        ExprKind::AssignLocal { value: Some(v), .. } => {
            find_and_mark_next_expr(v, hn_obj, hn_index)
        }
        ExprKind::Assign { target, value, .. } => {
            if let Some(found) = find_and_mark_next_expr(target, hn_obj, hn_index) {
                return Some(found);
            }
            match value {
                Some(v) => find_and_mark_next_expr(v, hn_obj, hn_index),
                None => None,
            }
        }
        ExprKind::Call {
            callee,
            args,
            receiver,
        } => {
            if let Some(found) = receiver
                .as_mut()
                .and_then(|r| find_and_mark_next_expr(r, hn_obj, hn_index))
            {
                return Some(found);
            }
            if let Some(found) = find_and_mark_next_expr(callee, hn_obj, hn_index) {
                return Some(found);
            }
            for arg in args {
                if let Some(found) = find_and_mark_next_expr(arg, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::New { callee, args }
        | ExprKind::CallMethod {
            receiver: callee,
            args,
            ..
        } => {
            if let Some(found) = find_and_mark_next_expr(callee, hn_obj, hn_index) {
                return Some(found);
            }
            for arg in args {
                if let Some(found) = find_and_mark_next_expr(arg, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::Member {
            base,
            name,
            namespace,
            ..
        } => {
            if let Some(found) = base
                .as_mut()
                .and_then(|b| find_and_mark_next_expr(b, hn_obj, hn_index))
            {
                return Some(found);
            }
            for slot in [name.as_mut(), namespace.as_mut()] {
                if let Some(slot) = slot
                    && let Some(found) = find_and_mark_next_expr(slot, hn_obj, hn_index)
                {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::Index { base, index } => {
            if let Some(found) = find_and_mark_next_expr(base, hn_obj, hn_index) {
                return Some(found);
            }
            find_and_mark_next_expr(index, hn_obj, hn_index)
        }
        ExprKind::Conditional { cond, then_, else_ } => {
            if let Some(found) = find_and_mark_next_expr(cond, hn_obj, hn_index) {
                return Some(found);
            }
            if let Some(found) = find_and_mark_next_expr(then_, hn_obj, hn_index) {
                return Some(found);
            }
            find_and_mark_next_expr(else_, hn_obj, hn_index)
        }
        ExprKind::Paren(inner) => find_and_mark_next_expr(inner, hn_obj, hn_index),
        ExprKind::Delete { target } => find_and_mark_next_expr(target, hn_obj, hn_index),
        ExprKind::IncAmt { value, .. } => find_and_mark_next_expr(value, hn_obj, hn_index),
        ExprKind::ObjectLit(pairs) => {
            for pair in pairs {
                if let Some(found) = find_and_mark_next_expr(&mut pair.value, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::ApplyType { object, params } => {
            if let Some(found) = find_and_mark_next_expr(object, hn_obj, hn_index) {
                return Some(found);
            }
            for param in params {
                if let Some(found) = find_and_mark_next_expr(param, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::Descendants { object, name } => {
            if let Some(found) = find_and_mark_next_expr(object, hn_obj, hn_index) {
                return Some(found);
            }
            find_and_mark_next_expr(name, hn_obj, hn_index)
        }
        ExprKind::SuperCall { name, args, .. } => {
            if let Some(found) = find_and_mark_next_expr(name, hn_obj, hn_index) {
                return Some(found);
            }
            for arg in args {
                if let Some(found) = find_and_mark_next_expr(arg, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::SuperConstruct { args, .. } => {
            for arg in args {
                if let Some(found) = find_and_mark_next_expr(arg, hn_obj, hn_index) {
                    return Some(found);
                }
            }
            None
        }
        ExprKind::SuperMember { prefix, name } => {
            let _ = prefix;
            find_and_mark_next_expr(name, hn_obj, hn_index)
        }
        ExprKind::GetDefByName { name, .. } | ExprKind::FindProperty { name } => {
            find_and_mark_next_expr(name, hn_obj, hn_index)
        }
        ExprKind::NameExpr {
            name, namespace, ..
        } => {
            if let Some(found) = name
                .as_mut()
                .and_then(|n| find_and_mark_next_expr(n, hn_obj, hn_index))
            {
                return Some(found);
            }
            match namespace {
                Some(n) => find_and_mark_next_expr(n, hn_obj, hn_index),
                None => None,
            }
        }
        ExprKind::Slot {
            scope, slot_object, ..
        } => {
            if let Some(found) = scope
                .as_mut()
                .and_then(|s| find_and_mark_next_expr(s, hn_obj, hn_index))
            {
                return Some(found);
            }
            match slot_object {
                Some(s) => find_and_mark_next_expr(s, hn_obj, hn_index),
                None => None,
            }
        }
        ExprKind::Pop(Some(resolved), _) => find_and_mark_next_expr(resolved, hn_obj, hn_index),
        ExprKind::Temp { value: Some(v), .. } => find_and_mark_next_expr(v, hn_obj, hn_index),
        ExprKind::HasNext { obj, index } => {
            if let Some(found) = obj
                .as_mut()
                .and_then(|o| find_and_mark_next_expr(o, hn_obj, hn_index))
            {
                return Some(found);
            }
            match index {
                Some(idx) => find_and_mark_next_expr(idx, hn_obj, hn_index),
                None => None,
            }
        }
        ExprKind::CheckFilter { object } => find_and_mark_next_expr(object, hn_obj, hn_index),
        ExprKind::Filter { object, predicate } => find_and_mark_next_expr(object, hn_obj, hn_index)
            .or_else(|| find_and_mark_next_expr(predicate, hn_obj, hn_index)),
        ExprKind::GetVariable { name, computed } => {
            if let Some(found) = find_and_mark_next_expr(name, hn_obj, hn_index) {
                return Some(found);
            }
            match computed {
                Some(c) => find_and_mark_next_expr(c, hn_obj, hn_index),
                None => None,
            }
        }
        _ => None,
    }
}
