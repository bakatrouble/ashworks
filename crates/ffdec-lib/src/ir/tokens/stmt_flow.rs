// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tokens for flow-control statements and loop labels.

use genco::quote;

use super::super::{ExprKind, ExprRef, Stmt, SwitchCase};
use super::printer::Printer;
use super::syntax::{CatchClause, Syntax, Toks};

/// Pre-assigned loop label name (`loop<id>`).
pub(super) fn loop_name(id: i64) -> String {
    format!("loop{id}")
}

impl<S: Syntax> Printer<'_, S> {
    /// `label: item` when the loop has a pre-assigned label.
    pub(super) fn labeled(label: Option<i64>, item: Toks<S>) -> Toks<S> {
        match label {
            Some(id) => S::labeled(&loop_name(id), &item),
            None => item,
        }
    }

    /// Comma-joined loop condition list; the last item is printed
    /// as a Boolean.
    pub(super) fn cond_list(&self, cond: &[ExprRef]) -> Toks<S> {
        let last = cond.len().saturating_sub(1);
        let items: Vec<Toks<S>> = cond
            .iter()
            .enumerate()
            .filter(|(_, item)| !matches!(item.kind, ExprKind::Empty))
            .map(|(index, item)| {
                if index == last {
                    self.bool_expr(item)
                } else {
                    self.expr(item)
                }
            })
            .collect();
        quote!($(for item in items join (, ) => $item))
    }

    /// `sep`-joined expression list (for-loop init/step).
    pub(super) fn expr_list(&self, items: &[ExprRef], sep: &str) -> Toks<S> {
        let children: Vec<Toks<S>> = items
            .iter()
            .filter(|item| !matches!(item.kind, ExprKind::Empty))
            .map(|item| self.expr(item))
            .collect();
        quote!($(for child in children join ($sep) => $child))
    }

    pub(super) fn if_stmt(&self, cond: &ExprRef, then_: &[Stmt], els: &[Stmt]) -> Toks<S> {
        let cond_t = self.bool_expr(cond);
        let then_body = self.commands(then_);
        match els {
            [] => S::if_(&cond_t, &then_body, None),
            [
                Stmt::If {
                    cond: inner_cond,
                    then_: inner_then,
                    els: inner_els,
                    ..
                },
            ] => {
                let block = S::block(&then_body);
                let else_t = self.if_stmt(inner_cond, inner_then, inner_els);
                quote!(if ($cond_t) $block else $else_t)
            }
            _ => S::if_(&cond_t, &then_body, Some(&self.commands(els))),
        }
    }

    pub(super) fn switch_stmt(
        &self,
        scrutinee: &ExprRef,
        cases: &[SwitchCase],
        label: Option<i64>,
    ) -> Toks<S> {
        let mut flat: Vec<(Option<Toks<S>>, Toks<S>)> = Vec::new();
        for case in cases {
            let body = self.commands(&case.body);
            let last = case.values.len().saturating_sub(1);
            for (index, value) in case.values.iter().enumerate() {
                flat.push((
                    (!matches!(value.kind, ExprKind::Default)).then(|| self.expr(value)),
                    if index == last {
                        body.clone()
                    } else {
                        Toks::new()
                    },
                ));
            }
        }
        Self::labeled(label, S::switch(self.expr(scrutinee), flat))
    }

    pub(super) fn try_stmt(&self, stmt: &Stmt) -> Toks<S> {
        let Stmt::Try {
            body,
            catches,
            finally,
        } = stmt
        else {
            return Toks::new();
        };
        let body_t = self.commands(body);
        let catch_bodies: Vec<Toks<S>> = catches
            .iter()
            .map(|catch| self.commands(&catch.body))
            .collect();
        let clauses: Vec<CatchClause<'_, S>> = catches
            .iter()
            .zip(&catch_bodies)
            .map(|(catch, body)| CatchClause {
                name: &catch.var,
                ty: (!catch.ty.is_empty()).then_some(catch.ty.as_str()),
                body,
            })
            .collect();
        let finally_stmts = finally.as_deref().unwrap_or(&[]);
        let finally_t =
            (catches.is_empty() || !finally_stmts.is_empty()).then(|| self.commands(finally_stmts));
        S::try_(&body_t, &clauses, finally_t.as_ref())
    }
}
