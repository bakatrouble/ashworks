// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flow-control statement token helpers (FLEX-275 S3).

use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::{ExprKind, Stmt};
use super::expr::{expr_bool_tokens, tokens_inner};
use super::stmt::{block_tokens, stmt_is_empty, stmt_semicoloned_tokens};

pub(super) fn loop_label_tokens(label: Option<i64>) -> Tokens {
    let mut t = Tokens::new();
    if let Some(id) = label {
        t.append(format!("loop{id}:"));
        t.push();
    }
    t
}

pub(super) fn cond_list_tokens(ctx: &PrintCtx, cond: &[super::super::ExprRef]) -> Tokens {
    let mut t = Tokens::new();
    let mut first = true;
    let last = cond.len().saturating_sub(1);
    for (i, item) in cond.iter().enumerate() {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if !first {
            t.append(", ");
        }
        first = false;
        if i == last {
            t.append(expr_bool_tokens(ctx, item));
        } else {
            t.append(tokens_inner(ctx, item));
        }
    }
    t
}

pub(super) fn expr_list_tokens(
    ctx: &PrintCtx,
    items: &[super::super::ExprRef],
    sep: &str,
) -> Tokens {
    let mut t = Tokens::new();
    let mut printed = 0;
    for item in items {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if printed > 0 {
            t.append(sep);
        }
        t.append(tokens_inner(ctx, item));
        printed += 1;
    }
    t
}

pub(super) fn if_tokens(
    ctx: &PrintCtx,
    cond: &super::super::ExprRef,
    then_: &[Stmt],
    els: &[Stmt],
) -> Tokens {
    let mut t = Tokens::new();
    t.append("if(");
    t.append(expr_bool_tokens(ctx, cond));
    t.append(")");
    t.append(block_tokens(ctx, then_));
    if !els.is_empty() {
        t.append(" ");
        t.append("else");
        if els.len() == 1 && matches!(els[0], Stmt::If { .. }) {
            t.append(" ");
            t.append(stmt_semicoloned_tokens(ctx, &els[0]));
        } else {
            t.append(block_tokens(ctx, els));
        }
    }
    t
}

pub(super) fn switch_tokens(
    ctx: &PrintCtx,
    scrutinee: &super::super::ExprRef,
    cases: &[super::super::SwitchCase],
    label: Option<i64>,
) -> Tokens {
    let mut t = loop_label_tokens(label);
    t.append("switch(");
    t.append(tokens_inner(ctx, scrutinee));
    t.append(")");
    t.append("{");
    for case in cases {
        for value in &case.values {
            t.push();
            if !matches!(value.kind, ExprKind::Default) {
                t.append("case ");
            }
            t.append(tokens_inner(ctx, value));
            t.append(":");
        }
        for stmt in &case.body {
            if stmt_is_empty(stmt) {
                continue;
            }
            t.push();
            t.append(stmt_semicoloned_tokens(ctx, stmt));
        }
    }
    t.push();
    t.append("}");
    t
}

pub(super) fn try_tokens_stmt(ctx: &PrintCtx, stmt: &Stmt) -> Option<Tokens> {
    let Stmt::Try {
        body,
        catches,
        finally,
    } = stmt
    else {
        return None;
    };
    let mut t = Tokens::new();
    t.append("try");
    t.append(block_tokens(ctx, body));
    for catch in catches {
        t.push();
        t.append("catch(");
        t.append(catch.var.clone());
        t.append(":");
        t.append(catch.ty.clone());
        t.append(")");
        t.append(block_tokens(ctx, &catch.body));
    }
    let finally_stmts = finally.as_deref().unwrap_or(&[]);
    if catches.is_empty() || !finally_stmts.is_empty() {
        t.push();
        t.append("finally");
        t.append(block_tokens(ctx, finally_stmts));
    }
    Some(t)
}

pub(super) fn break_tokens(keyword: &str, label: Option<i64>) -> Tokens {
    let mut t = Tokens::new();
    t.append(keyword);
    if let Some(id) = label {
        t.append(format!(" loop{id}"));
    }
    t
}
