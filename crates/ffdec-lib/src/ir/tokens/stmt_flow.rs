// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flow-control statement token emission (FLEX-275 S3).

use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::{ExprKind, ExprRef, Stmt, SwitchCase};
use super::expr::{emit_bool, emit_expr};
use super::sl;
use super::stmt::{emit_block, emit_semicoloned, stmt_is_empty};

pub(super) fn emit_while_label(label: Option<i64>, out: &mut Tokens) {
    if let Some(id) = label {
        out.append(format!("loop{id}:"));
        out.push();
    }
}

pub(super) fn emit_cond_list(ctx: &PrintCtx, cond: &[ExprRef], out: &mut Tokens) {
    let mut first = true;
    let last = cond.len().saturating_sub(1);
    for (i, item) in cond.iter().enumerate() {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if !first {
            sl(out, ", ");
        }
        first = false;
        if i == last {
            emit_bool(ctx, item, out);
        } else {
            emit_expr(ctx, item, out);
        }
    }
}

pub(super) fn emit_expr_list(ctx: &PrintCtx, items: &[ExprRef], sep: &str, out: &mut Tokens) {
    let mut printed = 0;
    for item in items {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if printed > 0 {
            out.append(sep.to_owned());
        }
        emit_expr(ctx, item, out);
        printed += 1;
    }
}

pub(super) fn emit_if(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &[Stmt],
    els: &[Stmt],
    out: &mut Tokens,
) {
    sl(out, "if(");
    emit_bool(ctx, cond, out);
    sl(out, ")");
    emit_block(ctx, then_, out);
    if !els.is_empty() {
        sl(out, " else");
        if els.len() == 1 && matches!(els[0], Stmt::If { .. }) {
            sl(out, " ");
            emit_semicoloned(ctx, &els[0], out);
        } else {
            emit_block(ctx, els, out);
        }
    }
}

pub(super) fn emit_switch(
    ctx: &PrintCtx,
    scrutinee: &ExprRef,
    cases: &[SwitchCase],
    label: Option<i64>,
    out: &mut Tokens,
) {
    emit_while_label(label, out);
    sl(out, "switch(");
    emit_expr(ctx, scrutinee, out);
    sl(out, ")");
    sl(out, "{");
    out.indent();
    let mut first_label = true;
    for case in cases {
        for value in &case.values {
            if !first_label {
                out.push();
            }
            first_label = false;
            if !matches!(value.kind, ExprKind::Default) {
                sl(out, "case ");
            }
            emit_expr(ctx, value, out);
            sl(out, ":");
        }
        let mut any = false;
        for stmt in &case.body {
            if stmt_is_empty(stmt) {
                continue;
            }
            if any {
                out.push();
            } else {
                out.indent();
                any = true;
            }
            emit_semicoloned(ctx, stmt, out);
        }
        if any {
            out.unindent();
        } else {
            out.push();
        }
    }
    out.unindent();
    sl(out, "}");
}

pub(super) fn emit_try_stmt(ctx: &PrintCtx, stmt: &Stmt, out: &mut Tokens) {
    let Stmt::Try {
        body,
        catches,
        finally,
    } = stmt
    else {
        return;
    };
    sl(out, "try");
    emit_block(ctx, body, out);
    for catch in catches {
        out.push();
        sl(out, "catch(");
        out.append(catch.var.clone());
        sl(out, ":");
        out.append(catch.ty.clone());
        sl(out, ")");
        emit_block(ctx, &catch.body, out);
    }
    let finally_stmts = finally.as_deref().unwrap_or(&[]);
    if catches.is_empty() || !finally_stmts.is_empty() {
        out.push();
        sl(out, "finally");
        emit_block(ctx, finally_stmts, out);
    }
}

pub(super) fn emit_break(keyword: &'static str, label: Option<i64>, out: &mut Tokens) {
    sl(out, keyword);
    if let Some(id) = label {
        out.append(format!(" loop{id}"));
    }
}
