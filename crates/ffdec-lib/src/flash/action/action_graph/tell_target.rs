// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tell-target restructuring scans (split from
//! `final_process` for the layout limit).
//! Step-7 flip onto IR statements: the set-target
//! action items convert to `tellTarget(...)` call
//! expressions, `_target` property reads to name /
//! `getProperty` call expressions, and tell targets
//! to `Stmt::As2TellTarget`.

use crate::flash::EcmaValue;
use crate::ir::query::const_ecma_value;
use crate::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

fn call_name_of(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::NameExpr { text, .. } => Some(text.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn name_text(expr: &ExprRef) -> Option<String> {
    match &expr.kind {
        ExprKind::NameExpr { text, .. } => Some(text.to_string()),
        _ => None,
    }
}

/// `tellTarget(string)` call argument (legacy
/// `SetTargetActionItem` with a literal target).
fn set_target_string(stmt: &Stmt) -> Option<String> {
    let Stmt::Expr(expr) = stmt else {
        return None;
    };
    if call_name_of(expr).as_deref() != Some("tellTarget") {
        return None;
    }
    match &expr.kind {
        ExprKind::Call { args, .. } if args.len() == 1 => match &args[0].kind {
            ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
            _ => None,
        },
        _ => None,
    }
}

/// `tellTarget(expr)` call argument (legacy
/// `SetTarget2ActionItem`).
fn set_target2_expr(stmt: &Stmt) -> Option<ExprRef> {
    let Stmt::Expr(expr) = stmt else {
        return None;
    };
    if call_name_of(expr).as_deref() != Some("tellTarget") {
        return None;
    }
    match &expr.kind {
        ExprKind::Call { args, .. } if args.len() == 1 => match &args[0].kind {
            ExprKind::Lit(Lit::Str(_)) => None,
            _ => Some(args[0].clone()),
        },
        _ => None,
    }
}

/// Whether an expression is a `_target` property read
/// (legacy `GetPropertyActionItem` index 11).
fn is_target_property(expr: &ExprRef) -> bool {
    if name_text(expr).as_deref() == Some("_target") {
        return true;
    }
    if call_name_of(expr).as_deref() == Some("getProperty")
        && let ExprKind::Call { args, .. } = &expr.kind
        && args.len() == 2
    {
        return name_text(&args[1]).as_deref() == Some("_target");
    }
    false
}

fn is_empty_string_result(expr: &ExprRef) -> bool {
    const_ecma_value(expr).is_some_and(|result| result == EcmaValue::Str(String::new()))
}

/// Both tell-target restructurings (Java finalProcess
/// first do-while loop and the empty-telltarget pass).
pub(super) fn tell_target_pass(list: &mut Vec<Stmt>) {
    // First loop: repeats until a pair is wrapped.
    loop {
        let wrapped = tell_target_scan_first(list);
        if !wrapped {
            break;
        }
    }
    // Second pass: empty telltargets.
    tell_target_scan_second(list);
}

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn tell_target_scan_first(list: &mut Vec<Stmt>) -> bool {
    let mut target_start: Option<usize> = None;
    let mut target_end: Option<usize> = None;
    let mut target: Option<ExprRef> = None;
    let mut t = 0usize;
    while t < list.len() {
        // Index-based scan (Java mutates during scan).
        let mut remove_current = false;
        let mut break_scan = false;
        {
            if let Stmt::Push {
                value: Some(value), ..
            } = &list[t]
            {
                if is_target_property(value) {
                    remove_current = true;
                } else if matches!(value.kind, ExprKind::As2Function { .. }) {
                    // Java list.set(t, pi.value): unwrap the push.
                    let value = value.clone();
                    list[t] = Stmt::Expr(value);
                }
            }
            if !remove_current
                && let Stmt::TempAssign {
                    value: Some(value), ..
                } = &list[t]
                && is_target_property(value)
            {
                remove_current = true;
            }
            if !remove_current {
                if let Some(text) = set_target_string(&list[t]) {
                    if text.is_empty() {
                        if target_start.is_some() {
                            target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        target = Some(Expr::new(ExprKind::Lit(Lit::Str(std::rc::Rc::from(
                            text.as_str(),
                        )))));
                        target_start = Some(t);
                    }
                }
                if !break_scan && let Some(target_expr) = set_target2_expr(&list[t]) {
                    if matches!(target_expr.kind, ExprKind::Pop(..) | ExprKind::Temp { .. }) {
                        remove_current = true;
                    } else if is_empty_string_result(&target_expr) {
                        if target_start.is_some() {
                            target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        target_start = Some(t);
                        target = Some(target_expr);
                    }
                }
            }
        }
        if remove_current {
            list.remove(t);
            continue;
        }
        if break_scan {
            break;
        }
        t += 1;
    }
    if let (Some(_), None) = (target_start, target_end) {
        let mut end = list.len();
        if end > 0 && matches!(list[end - 1], Stmt::ScriptEnd(_)) {
            end -= 1;
        }
        target_end = Some(end);
    }
    if let (Some(start), Some(end), Some(target_value)) = (target_start, target_end, target.clone())
    {
        let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
        let tell_stmt = Stmt::As2TellTarget {
            target: target_value,
            body: tell_items,
        };
        list.splice(start..=end, [tell_stmt]);
        return true;
    }
    false
}

#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn tell_target_scan_second(list: &mut Vec<Stmt>) {
    let mut target_start: Option<usize> = None;
    let mut target_end: Option<usize> = None;
    let mut target: Option<ExprRef> = None;
    let mut t = 0usize;
    while t < list.len() {
        let mut wrapped_now = false;
        {
            if let Some(text) = set_target_string(&list[t]) {
                if text.is_empty() {
                    if target_start.is_some() {
                        target_end = Some(t);
                    } else {
                        target_start = Some(t);
                        target = Some(Expr::new(ExprKind::Lit(Lit::Str(std::rc::Rc::from(
                            text.as_str(),
                        )))));
                    }
                } else if target_start.is_some() {
                    target_end = Some(t);
                }
            }
            if let Some(target_expr) = set_target2_expr(&list[t]) {
                if is_empty_string_result(&target_expr) {
                    if target_start.is_some() {
                        target_end = Some(t);
                    } else {
                        target_start = Some(t);
                        target = Some(target_expr);
                    }
                } else if target_start.is_some() {
                    target_end = Some(t);
                }
            }
            if matches!(list[t], Stmt::As2TellTarget { .. }) && target_start.is_some() {
                target_end = Some(t);
            }
        }
        if let (Some(start), Some(end), Some(target_value)) =
            (target_start, target_end, target.clone())
        {
            let is_tell = matches!(list[t], Stmt::As2TellTarget { .. });
            let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
            let tell_stmt = Stmt::As2TellTarget {
                target: target_value,
                body: tell_items,
            };
            let suffix_from = if is_tell { end } else { end + 1 };
            list.splice(start..suffix_from, [tell_stmt]);
            target_start = None;
            target_end = None;
            target = None;
            t = 0;
            wrapped_now = true;
        }
        if !wrapped_now {
            t += 1;
        }
    }
}
