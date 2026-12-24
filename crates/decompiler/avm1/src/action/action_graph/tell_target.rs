// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tell-target restructuring scans (split from
//! `final_process` for the layout limit).
//! Step-7 flip onto IR statements: the set-target
//! action items convert to `tellTarget(...)` call
//! expressions, `_target` property reads to name /
//! `getProperty` call expressions, and tell targets
//! to `Stmt::As2TellTarget`.

use ffdec_graph::eval_value::EcmaValue;
use ffdec_graph::ir::query::const_ecma_value;
use ffdec_graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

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

/// Outcome of one tell-target scan step.
enum TellScanOutcome {
    Advance,
    Removed,
    Break,
}

/// Tell-target scan state.
#[derive(Default)]
struct TellScan {
    target_start: Option<usize>,
    target_end: Option<usize>,
    target: Option<ExprRef>,
}

/// Push-unwrap removals of [`TellScan::step_first`]; true
/// when the current statement is removed.
fn tell_unwrap_remove(list: &mut [Stmt], t: usize) -> bool {
    if let Stmt::Push {
        value: Some(value), ..
    } = &list[t]
    {
        if is_target_property(value) {
            return true;
        } else if matches!(value.kind, ExprKind::As2Function { .. }) {
            // Java list.set(t, pi.value): unwrap the push.
            let value = value.clone();
            list[t] = Stmt::Expr(value);
        }
    }
    if let Stmt::TempAssign {
        value: Some(value), ..
    } = &list[t]
        && is_target_property(value)
    {
        return true;
    }
    false
}

impl TellScan {
    /// One first-scan step over `list[t]`.
    fn step_first(&mut self, list: &mut Vec<Stmt>, t: usize) -> TellScanOutcome {
        let mut remove_current = tell_unwrap_remove(list, t);
        let mut break_scan = false;
        {
            if !remove_current {
                if let Some(text) = set_target_string(&list[t]) {
                    if text.is_empty() {
                        if self.target_start.is_some() {
                            self.target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        self.target = Some(Expr::new(ExprKind::Lit(Lit::Str(std::rc::Rc::from(
                            text.as_str(),
                        )))));
                        self.target_start = Some(t);
                    }
                }
                if !break_scan && let Some(target_expr) = set_target2_expr(&list[t]) {
                    if matches!(target_expr.kind, ExprKind::Pop(..) | ExprKind::Temp { .. }) {
                        remove_current = true;
                    } else if is_empty_string_result(&target_expr) {
                        if self.target_start.is_some() {
                            self.target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        self.target_start = Some(t);
                        self.target = Some(target_expr);
                    }
                }
            }
        }
        if remove_current {
            list.remove(t);
            return TellScanOutcome::Removed;
        }
        if break_scan {
            return TellScanOutcome::Break;
        }
        TellScanOutcome::Advance
    }

    /// One second-scan step over `list[t]`; `true` when a bare
    /// range was wrapped (scan restarts at 0).
    fn step_second(&mut self, list: &mut Vec<Stmt>, t: usize) -> bool {
        {
            if let Some(text) = set_target_string(&list[t]) {
                if text.is_empty() {
                    if self.target_start.is_some() {
                        self.target_end = Some(t);
                    } else {
                        self.target_start = Some(t);
                        self.target = Some(Expr::new(ExprKind::Lit(Lit::Str(std::rc::Rc::from(
                            text.as_str(),
                        )))));
                    }
                } else if self.target_start.is_some() {
                    self.target_end = Some(t);
                }
            }
            if let Some(target_expr) = set_target2_expr(&list[t]) {
                if is_empty_string_result(&target_expr) {
                    if self.target_start.is_some() {
                        self.target_end = Some(t);
                    } else {
                        self.target_start = Some(t);
                        self.target = Some(target_expr);
                    }
                } else if self.target_start.is_some() {
                    self.target_end = Some(t);
                }
            }
            if matches!(list[t], Stmt::As2TellTarget { .. }) && self.target_start.is_some() {
                self.target_end = Some(t);
            }
        }
        if let (Some(start), Some(end), Some(target_value)) =
            (self.target_start, self.target_end, self.target.clone())
        {
            let is_tell = matches!(list[t], Stmt::As2TellTarget { .. });
            let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
            let tell_stmt = Stmt::As2TellTarget {
                target: target_value,
                body: tell_items,
            };
            let suffix_from = if is_tell { end } else { end + 1 };
            list.splice(start..suffix_from, [tell_stmt]);
            self.target_start = None;
            self.target_end = None;
            self.target = None;
            return true;
        }
        false
    }
}

fn tell_target_scan_first(list: &mut Vec<Stmt>) -> bool {
    let mut scan = TellScan::default();
    let mut t = 0usize;
    while t < list.len() {
        match scan.step_first(list, t) {
            TellScanOutcome::Advance => t += 1,
            TellScanOutcome::Removed => {}
            TellScanOutcome::Break => break,
        }
    }
    if let (Some(_), None) = (scan.target_start, scan.target_end) {
        let mut end = list.len();
        if end > 0 && matches!(list[end - 1], Stmt::ScriptEnd(_)) {
            end -= 1;
        }
        scan.target_end = Some(end);
    }
    if let (Some(start), Some(end), Some(target_value)) =
        (scan.target_start, scan.target_end, scan.target.clone())
    {
        let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
        let tell_stmt = Stmt::As2TellTarget {
            target: target_value,
            body: tell_items,
        };
        let splice_end = (end + 1).min(list.len());
        list.splice(start..splice_end, [tell_stmt]);
        return true;
    }
    false
}

fn tell_target_scan_second(list: &mut Vec<Stmt>) {
    let mut scan = TellScan::default();
    let mut t = 0usize;
    while t < list.len() {
        if scan.step_second(list, t) {
            t = 0;
        } else {
            t += 1;
        }
    }
}
