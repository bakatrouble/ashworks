// SPDX-License-Identifier: LGPL-3.0-or-later
//! Late arm groups of `eq_inner` (split of
//! `avm2/equal.rs` for the layout
//! limit).

use std::collections::HashSet;

use crate::graph::ir::final_process::avm2::equal::{Pair, exprs_equal_guarded, list_eq, opt_eq};
use crate::graph::ir::{ExprKind, ExprRef};

pub(super) fn eq_group_c(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> Option<bool> {
    match (&a.kind, &b.kind) {
        (ExprKind::Comma(aa), ExprKind::Comma(ab))
        | (ExprKind::ArrayLit(aa), ExprKind::ArrayLit(ab)) => Some(list_eq(aa, ab, seen)),
        (ExprKind::ObjectLit(pa), ExprKind::ObjectLit(pb)) => Some(
            pa.len() == pb.len()
                && pa.iter().zip(pb.iter()).all(|(x, y)| {
                    x.name_paren == y.name_paren
                        && exprs_equal_guarded(&x.name, &y.name, seen)
                        && exprs_equal_guarded(&x.value, &y.value, seen)
                }),
        ),
        (
            ExprKind::IncAmt {
                value: va,
                increment: ia,
                integer: na,
                ..
            },
            ExprKind::IncAmt {
                value: vb,
                increment: ib,
                integer: nb,
                ..
            },
        ) => Some(ia == ib && na == nb && exprs_equal_guarded(va, vb, seen)),
        (
            ExprKind::ApplyType {
                object: oa,
                params: pa,
            },
            ExprKind::ApplyType {
                object: ob,
                params: pb,
            },
        ) => Some(exprs_equal_guarded(oa, ob, seen) && list_eq(pa, pb, seen)),
        (
            ExprKind::Descendants {
                object: oa,
                name: na,
            },
            ExprKind::Descendants {
                object: ob,
                name: nb,
            },
        ) => Some(exprs_equal_guarded(oa, ob, seen) && exprs_equal_guarded(na, nb, seen)),
        (
            ExprKind::SuperMember {
                prefix: pa,
                name: na,
            },
            ExprKind::SuperMember {
                prefix: pb,
                name: nb,
            },
        ) => Some(opt_eq(pa.as_ref(), pb.as_ref(), seen) && exprs_equal_guarded(na, nb, seen)),
        (
            ExprKind::SuperCall {
                prefix: pa,
                name: na,
                args: aa,
            },
            ExprKind::SuperCall {
                prefix: pb,
                name: nb,
                args: ab,
            },
        ) => Some(
            opt_eq(pa.as_ref(), pb.as_ref(), seen)
                && exprs_equal_guarded(na, nb, seen)
                && list_eq(aa, ab, seen),
        ),
        (
            ExprKind::SuperConstruct {
                prefix: pa,
                args: aa,
            },
            ExprKind::SuperConstruct {
                prefix: pb,
                args: ab,
            },
        ) => Some(opt_eq(pa.as_ref(), pb.as_ref(), seen) && list_eq(aa, ab, seen)),
        _ => None,
    }
}

pub(super) fn eq_group_d(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> Option<bool> {
    match (&a.kind, &b.kind) {
        (
            ExprKind::GetDefByName {
                qualified: qa,
                ns_prefix: na,
                name: mua,
            },
            ExprKind::GetDefByName {
                qualified: qb,
                ns_prefix: nb,
                name: mub,
            },
        ) => Some(qa == qb && na == nb && exprs_equal_guarded(mua, mub, seen)),
        (
            ExprKind::NameExpr {
                text: ta,
                name: na,
                namespace: nsa,
            },
            ExprKind::NameExpr {
                text: tb,
                name: nb,
                namespace: nsb,
            },
        ) => Some(
            ta == tb
                && opt_eq(na.as_ref(), nb.as_ref(), seen)
                && opt_eq(nsa.as_ref(), nsb.as_ref(), seen),
        ),
        (ExprKind::This { display: da, .. }, ExprKind::This { display: db, .. }) => Some(da == db),
        (
            ExprKind::Exception {
                variable_name: va,
                type_name: ta,
                catch_all: ca,
                ..
            },
            ExprKind::Exception {
                variable_name: vb,
                type_name: tb,
                catch_all: cb,
                ..
            },
        ) => Some(va == vb && ta == tb && ca == cb),
        (
            ExprKind::FunctionRef {
                method_index: ma,
                script_index: sa,
                class_index: ca,
                ..
            },
            ExprKind::FunctionRef {
                method_index: mb,
                script_index: sb,
                class_index: cb,
                ..
            },
        ) => Some(ma == mb && sa == sb && ca == cb),
        (ExprKind::Pop(pa, _), ExprKind::Pop(pb, _)) => {
            Some(opt_eq(pa.as_ref(), pb.as_ref(), seen))
        }
        (
            ExprKind::Opaque {
                name: na,
                rendered: ra,
                ..
            },
            ExprKind::Opaque {
                name: nb,
                rendered: rb,
                ..
            },
        ) => Some(na == nb && ra == rb),
        _ => None,
    }
}
