// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flow-control statement token emission (FLEX-275 S3).

use genco::quote;
use genco_as3::Tokens;
use genco_as3::{Catch, IfItem, LabeledItem, OwnedCase, StandaloneBlockItem, SwitchItem, TryItem};

use super::super::names::PrintCtx;
use super::super::{ExprKind, ExprRef, Stmt, SwitchCase};
use super::expr::{emit_bool, emit_expr};
use super::stmt::emit_commands;

fn expr_child(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_expr(ctx, expr, &mut tokens);
    tokens
}

fn bool_child(ctx: &PrintCtx, expr: &ExprRef) -> Tokens {
    let mut tokens = Tokens::new();
    emit_bool(ctx, expr, &mut tokens);
    tokens
}

fn body_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    let mut out = Tokens::new();
    emit_commands(ctx, stmts, &mut out);
    out
}

fn loop_label(label: Option<i64>) -> Option<String> {
    label.map(|id| ["loop".to_string(), id.to_string()].concat())
}

pub(super) fn emit_while_label(label: Option<i64>, out: &mut Tokens) {
    if let Some(text) = loop_label(label) {
        out.append(quote!($(&text):));
    }
}

pub(super) fn emit_cond_list(ctx: &PrintCtx, cond: &[ExprRef], out: &mut Tokens) {
    let last = cond.len().saturating_sub(1);
    let items: Vec<Tokens> = cond
        .iter()
        .enumerate()
        .filter(|(_, item)| !matches!(item.kind, ExprKind::Empty))
        .map(|(index, item)| {
            if index == last {
                bool_child(ctx, item)
            } else {
                expr_child(ctx, item)
            }
        })
        .collect();
    let result: Tokens = quote!($(for item in &items join (, ) => $item));
    out.append(result);
}

pub(super) fn emit_expr_list(ctx: &PrintCtx, items: &[ExprRef], sep: &str, out: &mut Tokens) {
    let children: Vec<Tokens> = items
        .iter()
        .filter(|item| !matches!(item.kind, ExprKind::Empty))
        .map(|item| expr_child(ctx, item))
        .collect();
    let result: Tokens = quote!($(for item in &children join ($sep) => $item));
    out.append(result);
}

fn if_tokens(ctx: &PrintCtx, cond: &ExprRef, then_: &[Stmt], els: &[Stmt]) -> Tokens {
    let cond_t = bool_child(ctx, cond);
    let then_body = body_tokens(ctx, then_);
    if els.is_empty() {
        return IfItem::tokens(&cond_t, &then_body, None);
    }
    if els.len() == 1
        && let Stmt::If {
            cond: inner_cond,
            then_: inner_then,
            els: inner_els,
        } = &els[0]
    {
        let block = StandaloneBlockItem::tokens(&then_body);
        let else_t = if_tokens(ctx, inner_cond, inner_then, inner_els);
        quote!(if ($(&cond_t)) $(&block) else $(&else_t))
    } else {
        let else_body = body_tokens(ctx, els);
        IfItem::tokens(&cond_t, &then_body, Some(&else_body))
    }
}

pub(super) fn emit_if(
    ctx: &PrintCtx,
    cond: &ExprRef,
    then_: &[Stmt],
    els: &[Stmt],
    out: &mut Tokens,
) {
    out.append(if_tokens(ctx, cond, then_, els));
}

pub(super) fn emit_switch(
    ctx: &PrintCtx,
    scrutinee: &ExprRef,
    cases: &[SwitchCase],
    label: Option<i64>,
    out: &mut Tokens,
) {
    let scrutinee_t = expr_child(ctx, scrutinee);
    let empty = Tokens::new();
    let mut owned_cases: Vec<OwnedCase> = Vec::new();
    for case in cases {
        let body = body_tokens(ctx, &case.body);
        let last = case.values.len().saturating_sub(1);
        for (index, value) in case.values.iter().enumerate() {
            let value_t = if matches!(value.kind, ExprKind::Default) {
                None
            } else {
                Some(expr_child(ctx, value))
            };
            owned_cases.push(OwnedCase {
                value: value_t,
                body: if index == last {
                    body.clone()
                } else {
                    empty.clone()
                },
            });
        }
    }
    let switch_tokens = quote!($(SwitchItem {
        value: scrutinee_t,
        cases: owned_cases,
    }));
    if let Some(text) = loop_label(label) {
        out.append(LabeledItem::tokens(&text, &switch_tokens));
    } else {
        out.append(switch_tokens);
    }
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
    let body_t = body_tokens(ctx, body);
    let catch_bodies: Vec<Tokens> = catches
        .iter()
        .map(|catch| body_tokens(ctx, &catch.body))
        .collect();
    let catch_refs: Vec<Catch<'_>> = catches
        .iter()
        .zip(catch_bodies.iter())
        .map(|(catch, body)| Catch {
            name: &catch.var,
            ty: &catch.ty,
            body,
        })
        .collect();
    let finally_stmts = finally.as_deref().unwrap_or(&[]);
    let finally_t =
        (catches.is_empty() || !finally_stmts.is_empty()).then(|| body_tokens(ctx, finally_stmts));
    let result = TryItem::tokens(&body_t, &catch_refs, finally_t.as_ref());
    out.append(result);
}

pub(super) fn emit_break(keyword: &'static str, label: Option<i64>, out: &mut Tokens) {
    let label_text = loop_label(label);
    let result: Tokens = if let Some(text) = &label_text {
        let text: &str = text;
        quote!($keyword $text)
    } else {
        quote!($keyword)
    };
    out.append(result);
}
