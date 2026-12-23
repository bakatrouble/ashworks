// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tell-target restructuring scans of
//! `ActionGraph.finalProcess` on the IR (AS2 boundary):
//! wrap SetTarget/SetTarget2 runs
//! into tell-target statements, dropping dead
//! `_target` property pushes along the way.
//!
//! Legacy item forms map to IR as follows:
//! `PushItem(GetPropertyActionItem[11])` is a push
//! of the `_target` name expr or a `getProperty`
//! call with the `_target` property argument;
//! `SetTargetActionItem` is a `tellTarget` call
//! with a string-literal argument, `SetTarget2`
//! the same call with a computed argument.

use std::rc::Rc;

use crate::graph::eval_value::EcmaValue;

use crate::graph::ir::eval::eval_const;
use crate::graph::ir::final_process::stmt_line;
use crate::graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

/// Property index 11 name (`PROPERTY_NAMES[11]`).
const TARGET_PROPERTY: &str = "_target";

/// Whether the expr is the `_target` property read.
fn is_target_property(expr: &ExprRef) -> bool {
    match &expr.kind {
        ExprKind::NameExpr { text, .. } => text.as_ref() == TARGET_PROPERTY,
        ExprKind::Call { callee, args, .. } => {
            matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "getProperty")
                && args.len() == 2
                && is_target_property(&args[1])
        }
        _ => false,
    }
}

/// String-literal argument of a `tellTarget` call
/// (SetTarget form), or `None` for computed targets.
fn tell_target_string(stmt: &Stmt) -> Option<String> {
    let Stmt::Expr(e) = stmt else {
        return None;
    };
    let ExprKind::Call {
        callee,
        args,
        receiver: None,
    } = &e.kind
    else {
        return None;
    };
    if !matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "tellTarget")
        || args.len() != 1
    {
        return None;
    }
    match &args[0].kind {
        ExprKind::Lit(Lit::Str(text)) => Some(text.to_string()),
        _ => None,
    }
}

/// Computed target argument of a `tellTarget` call
/// (SetTarget2 form; string-literal calls are the
/// SetTarget form and return `None` here).
fn tell_target_expr(stmt: &Stmt) -> Option<ExprRef> {
    let Stmt::Expr(e) = stmt else {
        return None;
    };
    let ExprKind::Call {
        callee,
        args,
        receiver: None,
    } = &e.kind
    else {
        return None;
    };
    if !matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "tellTarget")
        || args.len() != 1
        || matches!(args[0].kind, ExprKind::Lit(Lit::Str(_)))
    {
        return None;
    }
    Some(args[0].clone())
}

fn is_empty_string_result(expr: &ExprRef) -> bool {
    eval_const(expr, &mut super::super::super::eval_ctx::EvalCtx::new())
        == Some(EcmaValue::Str(String::new()))
}

/// Both tell-target restructurings (Java
/// finalProcess first loop and the empty-telltarget
/// pass).
pub(super) fn tell_target_pass(list: &mut Vec<Stmt>) {
    loop {
        if !tell_target_scan_first(list) {
            break;
        }
    }
    tell_target_scan_second(list);
}

fn tell_target_scan_first(list: &mut Vec<Stmt>) -> bool {
    let mut scan = TellScan::default();
    let mut t = 0usize;
    while t < list.len() {
        match scan.step(list, t) {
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
    if let (Some(start), Some(end)) = (scan.target_start, scan.target_end) {
        // Out-of-range scan marks (block running to the list end
        // or past it) leave the list untouched instead of slicing.
        if end > list.len() || start >= end {
            return false;
        }
        let Some(target_value) = scan.target else {
            return false;
        };
        let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
        let mut new_list: Vec<Stmt> = list[..start].to_vec();
        new_list.push(Stmt::As2TellTarget {
            target: target_value,
            body: tell_items,
        });
        new_list.extend_from_slice(&list[(end + 1).min(list.len())..]);
        *list = new_list;
        return true;
    }
    false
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

impl TellScan {
    /// One scan step over `list[t]`.
    fn step(&mut self, list: &mut Vec<Stmt>, t: usize) -> TellScanOutcome {
        let mut break_scan = false;
        // Push unwraps/removals and set-temporary
        // self.target-property removals (Java first block).
        let mut remove_current = tell_unwrap_remove(list, t);
        if !remove_current {
            if let Some(text) = tell_target_string(&list[t]) {
                if text.is_empty() {
                    if self.target_start.is_some() {
                        self.target_end = Some(t);
                        break_scan = true;
                    }
                } else {
                    self.target = Some(Expr::at(
                        ExprKind::Lit(Lit::Str(Rc::from(text.as_str()))),
                        stmt_line(&list[t]),
                    ));
                    self.target_start = Some(t);
                }
            }
            if !break_scan && let Some(target_expr) = tell_target_expr(&list[t]) {
                if matches!(target_expr.kind, ExprKind::Pop(_, _))
                    || matches!(
                        target_expr.kind,
                        ExprKind::Temp {
                            set: false,
                            dup: false,
                            dup_src: false,
                            ..
                        }
                    )
                {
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
        if let Some(text) = tell_target_string(&list[t]) {
            if text.is_empty() {
                if self.target_start.is_some() {
                    self.target_end = Some(t);
                } else {
                    self.target_start = Some(t);
                    self.target = Some(Expr::at(
                        ExprKind::Lit(Lit::Str(Rc::from(text.as_str()))),
                        stmt_line(&list[t]),
                    ));
                }
            } else if self.target_start.is_some() {
                self.target_end = Some(t);
            }
        }
        if let Some(target_expr) = tell_target_expr(&list[t]) {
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
        if let (Some(start), Some(end), Some(target_value)) =
            (self.target_start, self.target_end, &self.target)
            && start < end
            && end <= list.len()
        {
            let is_tell = matches!(list[t], Stmt::As2TellTarget { .. });
            let tell_items: Vec<Stmt> = list[start + 1..end].to_vec();
            let mut new_list: Vec<Stmt> = list[..start].to_vec();
            new_list.push(Stmt::As2TellTarget {
                target: target_value.clone(),
                body: tell_items,
            });
            let suffix_from = if is_tell {
                end
            } else {
                (end + 1).min(list.len())
            };
            new_list.extend_from_slice(&list[suffix_from..]);
            *list = new_list;
            self.target_start = None;
            self.target_end = None;
            self.target = None;
            return true;
        }
        false
    }
}

/// Push-unwrap removals of
/// [`tell_target_scan_first`]; true when the current
/// statement is removed.
fn tell_unwrap_remove(list: &mut [Stmt], t: usize) -> bool {
    if let Stmt::Push {
        value: Some(value), ..
    } = &list[t]
    {
        if is_target_property(value) {
            return true;
        } else if matches!(value.kind, ExprKind::As2Function { .. }) {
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
