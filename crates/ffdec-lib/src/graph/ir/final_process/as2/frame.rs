// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame-loaded boolean branch resolution of
//! `ActionGraph.finalProcess` on the IR (AS2 boundary): the
//! Push(false-ish) +
//! IfFrameLoaded + If triple folds into a bare
//! frame-loaded statement, or materializes a temp
//! flag when the branch has an else side.
//!
//! Legacy forms: `TrueItem`/`FalseItem` and literal
//! direct values convert to `Lit` expressions;
//! unresolved pops are `Pop(None)`; the wait-action
//! store size is retained on `As2IfFrameLoaded`.

use std::rc::Rc;

use crate::graph::ecma::{to_boolean, to_number_as2};
use crate::graph::eval_value::EcmaValue;

use crate::graph::ir::final_process::as2::As2FinalCtx;
use crate::graph::ir::{Expr, ExprKind, ExprRef, Lit, Stmt};

fn lit_ecma(lit: &Lit) -> Option<EcmaValue> {
    match lit {
        Lit::Bool(b) => Some(EcmaValue::Bool(*b)),
        Lit::Int(v, _, _) => Some(EcmaValue::Number(f64::from(*v))),
        Lit::Number(n) => Some(EcmaValue::Number(*n)),
        Lit::NaN => Some(EcmaValue::Number(f64::NAN)),
        Lit::Float(f) => Some(EcmaValue::Number(f64::from(*f))),
        Lit::Str(s) => Some(EcmaValue::Str(s.to_string())),
        Lit::Null | Lit::Undefined | Lit::Float4(_) | Lit::Decimal(_) | Lit::DecimalNaN => None,
    }
}

/// Java `hasFrameLoadedBooleanValue` over a literal
/// expression (true/false items convert to bool
/// literals; computed direct values convert to
/// non-literal forms and fail here as upstream).
fn has_bool_value(version: i32, expr: &ExprRef, value: bool) -> bool {
    let ExprKind::Lit(lit) = &expr.kind else {
        return false;
    };
    let Some(result) = lit_ecma(lit) else {
        return false;
    };
    if version <= 4 {
        let number = to_number_as2(&result);
        return (!number.is_nan() && number != 0.0) == value;
    }
    to_boolean(&result) == value
}

/// Value expr of a push statement (Java
/// `PushItem.value()`), or the statement-as-expr
/// fallback the legacy materialize path uses.
fn push_value_or_stmt(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Push {
            value: Some(value), ..
        } => Some(value.clone()),
        _ => stmt_as_expr(stmt),
    }
}

fn stmt_as_expr(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(e) => Some(e.clone()),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
            declared,
        } => Some(Expr::at(
            ExprKind::AssignLocal {
                reg: *reg,
                value: value.clone(),
                compound_op: compound_op.clone(),
                compound_value: compound_value.clone(),
                ty: ty.clone(),
                hide_value: *hide_value,
                declared_ty: if *declared { ty.clone() } else { None },
            },
            stmt_line_of(stmt),
        )),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
            declared,
        } => Some(Expr::at(
            ExprKind::Assign {
                target: target.clone(),
                value: value.clone(),
                compound: compound.clone(),
                ty: ty.clone(),
                declared_ty: if *declared { ty.clone() } else { None },
                init_property: false,
            },
            stmt_line_of(stmt),
        )),
        _ => None,
    }
}

fn stmt_line_of(stmt: &Stmt) -> i32 {
    super::super::stmt_line(stmt)
}

fn name_expr_ref(text: &str, line: i32) -> ExprRef {
    Expr::at(
        ExprKind::NameExpr {
            text: Rc::from(text),
            name: None,
            namespace: None,
        },
        line,
    )
}

/// Java `resolveFrameLoadedBooleanBranches`.
pub(super) fn resolve_frame_loaded(list: &mut Vec<Stmt>, ctx: &mut As2FinalCtx<'_>) {
    let mut i = 0usize;
    while i + 2 < list.len() {
        if !matches_frame_loaded_triple(ctx.version, list, i) {
            i += 1;
            continue;
        }
        let Stmt::If { els, .. } = &list[i + 2] else {
            i += 1;
            continue;
        };
        if !els.is_empty() {
            let name = ctx.allocate_flag();
            let Some(saved) = push_value_or_stmt(&list[i]) else {
                i += 1;
                continue;
            };
            let (replacement, frame, store_size) = {
                let Stmt::As2IfFrameLoaded {
                    frame,
                    body,
                    store_size,
                } = &list[i + 1]
                else {
                    i += 1;
                    continue;
                };
                let replacement = push_value_or_stmt(&body[1]);
                (replacement, frame.clone(), *store_size)
            };
            let Some(replacement) = replacement else {
                i += 1;
                continue;
            };
            let line = stmt_line_of(&list[i]);
            list[i] = Stmt::Expr(Expr::at(
                ExprKind::As2VarDecl {
                    name: name_expr_ref(&name, line),
                    value: Some(saved),
                },
                line,
            ));
            let set_var = Expr::at(
                ExprKind::Assign {
                    target: name_expr_ref(&name, line),
                    value: Some(replacement),
                    compound: None,
                    ty: None,
                    declared_ty: None,
                    init_property: false,
                },
                line,
            );
            list[i + 1] = Stmt::As2IfFrameLoaded {
                frame,
                body: vec![Stmt::Expr(set_var)],
                store_size,
            };
            let condition_line = match &list[i + 2] {
                Stmt::If { cond, .. } => cond.line,
                _ => line,
            };
            if let Stmt::If { cond, .. } = &mut list[i + 2] {
                *cond = Expr::at(
                    ExprKind::GetVariable {
                        name: name_expr_ref(&name, condition_line),
                        computed: None,
                    },
                    condition_line,
                );
            }
            i += 1;
            continue;
        }
        // Fold shape: bare frame-loaded around the
        // branch's true side.
        let (frame, store_size, then_) = {
            let Stmt::As2IfFrameLoaded {
                frame, store_size, ..
            } = &list[i + 1]
            else {
                i += 1;
                continue;
            };
            let Stmt::If { then_, .. } = &list[i + 2] else {
                i += 1;
                continue;
            };
            (frame.clone(), *store_size, then_.clone())
        };
        list[i] = Stmt::As2IfFrameLoaded {
            frame,
            body: then_,
            store_size,
        };
        list.remove(i + 1);
        list.remove(i + 1);
    }
}

fn matches_frame_loaded_triple(version: i32, list: &[Stmt], i: usize) -> bool {
    let Some(Stmt::Push {
        value: Some(saved), ..
    }) = list.get(i)
    else {
        return false;
    };
    if !has_bool_value(version, saved, false) {
        return false;
    }
    let Some(Stmt::As2IfFrameLoaded {
        body,
        store_size: Some(2),
        ..
    }) = list.get(i + 1)
    else {
        return false;
    };
    let Some(Stmt::If { cond, .. }) = list.get(i + 2) else {
        return false;
    };
    // Unwrap double negations (Java Not-of-Not).
    let mut condition: &ExprRef = cond;
    while let ExprKind::Unary {
        op: crate::graph::ir::UnOp::Not,
        operand,
        ..
    } = &condition.kind
        && matches!(
            operand.kind,
            ExprKind::Unary {
                op: crate::graph::ir::UnOp::Not,
                ..
            }
        )
    {
        condition = operand;
    }
    if body.len() != 2 {
        return false;
    }
    if !matches!(body[0], Stmt::Pop(None, _)) {
        return false;
    }
    let Some(second_value) = push_value_or_stmt(&body[1]) else {
        return false;
    };
    if !has_bool_value(version, &second_value, true) {
        return false;
    }
    matches!(condition.kind, ExprKind::Pop(None, _))
}
