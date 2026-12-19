// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 tokens for flow-control statements and loop labels.

use genco::quote;
use genco_as3::{
    Catch, IfItem, LabeledItem, OwnedCase, StandaloneBlockItem, SwitchItem, Tokens, TryItem,
};

use super::super::names::PrintCtx;
use super::super::{ExprKind, ExprRef, Stmt, SwitchCase};
use super::expr::{expr_bool_tokens, expr_tokens};
use super::stmt::commands_tokens;

/// Pre-assigned loop label name (`loop<id>`).
pub(super) fn loop_name(id: i64) -> String {
    format!("loop{id}")
}

/// `label: item` when the loop has a pre-assigned label.
pub(super) fn labeled(label: Option<i64>, item: Tokens) -> Tokens {
    match label {
        Some(id) => LabeledItem::tokens(&loop_name(id), &item),
        None => item,
    }
}

/// Comma-joined loop condition list; the last item is printed as
/// a Boolean.
pub(super) fn cond_list_tokens(ctx: &PrintCtx, cond: &[ExprRef]) -> Tokens {
    let last = cond.len().saturating_sub(1);
    let items: Vec<Tokens> = cond
        .iter()
        .enumerate()
        .filter(|(_, item)| !matches!(item.kind, ExprKind::Empty))
        .map(|(index, item)| {
            if index == last {
                expr_bool_tokens(ctx, item)
            } else {
                expr_tokens(ctx, item)
            }
        })
        .collect();
    quote!($(for item in items join (, ) => $item))
}

/// `sep`-joined expression list (for-loop init/step).
pub(super) fn expr_list_tokens(ctx: &PrintCtx, items: &[ExprRef], sep: &str) -> Tokens {
    let children: Vec<Tokens> = items
        .iter()
        .filter(|item| !matches!(item.kind, ExprKind::Empty))
        .map(|item| expr_tokens(ctx, item))
        .collect();
    quote!($(for child in children join ($sep) => $child))
}

pub(super) fn if_tokens(ctx: &PrintCtx, cond: &ExprRef, then_: &[Stmt], els: &[Stmt]) -> Tokens {
    let cond_t = expr_bool_tokens(ctx, cond);
    let then_body = commands_tokens(ctx, then_);
    match els {
        [] => IfItem::tokens(&cond_t, &then_body, None),
        [
            Stmt::If {
                cond: inner_cond,
                then_: inner_then,
                els: inner_els,
            },
        ] => {
            let block = StandaloneBlockItem::tokens(&then_body);
            let else_t = if_tokens(ctx, inner_cond, inner_then, inner_els);
            quote!(if ($cond_t) $block else $else_t)
        }
        _ => IfItem::tokens(&cond_t, &then_body, Some(&commands_tokens(ctx, els))),
    }
}

pub(super) fn switch_tokens(
    ctx: &PrintCtx,
    scrutinee: &ExprRef,
    cases: &[SwitchCase],
    label: Option<i64>,
) -> Tokens {
    let mut owned_cases: Vec<OwnedCase> = Vec::new();
    for case in cases {
        let body = commands_tokens(ctx, &case.body);
        let last = case.values.len().saturating_sub(1);
        for (index, value) in case.values.iter().enumerate() {
            owned_cases.push(OwnedCase {
                value: (!matches!(value.kind, ExprKind::Default)).then(|| expr_tokens(ctx, value)),
                body: if index == last {
                    body.clone()
                } else {
                    Tokens::new()
                },
            });
        }
    }
    let switch = quote!($(SwitchItem {
        value: expr_tokens(ctx, scrutinee),
        cases: owned_cases,
    }));
    labeled(label, switch)
}

pub(super) fn try_stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    let Stmt::Try {
        body,
        catches,
        finally,
    } = stmt
    else {
        return Tokens::new();
    };
    let body_t = commands_tokens(ctx, body);
    let catch_bodies: Vec<Tokens> = catches
        .iter()
        .map(|catch| commands_tokens(ctx, &catch.body))
        .collect();
    let catch_refs: Vec<Catch<'_>> = catches
        .iter()
        .zip(&catch_bodies)
        .map(|(catch, body)| Catch {
            name: &catch.var,
            ty: &catch.ty,
            body,
        })
        .collect();
    let finally_stmts = finally.as_deref().unwrap_or(&[]);
    let finally_t = (catches.is_empty() || !finally_stmts.is_empty())
        .then(|| commands_tokens(ctx, finally_stmts));
    TryItem::tokens(&body_t, &catch_refs, finally_t.as_ref())
}
