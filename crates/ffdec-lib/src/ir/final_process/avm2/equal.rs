// SPDX-License-Identifier: LGPL-3.0-or-later
//! Structural value equality for the AVM2
//! final-process segments (Java `objectsValueEquals`
//! over item `equals`): per-kind recursion mirroring
//! the legacy `item_equals` overrides (locals by
//! register only, binaries by operator + sides).
//! Legacy `TemporaryItem` has no `item_equals`
//! override, so comparisons reaching a temp node are
//! false, as the legacy port evaluated over clones.

use std::collections::HashSet;
use std::rc::Rc;

use crate::ir::{ExprKind, ExprRef};

pub(super) type Pair = (usize, usize);

fn ptr(expr: &ExprRef) -> usize {
    Rc::as_ptr(expr).cast::<()>() as usize
}

pub(super) fn opt_eq(a: Option<&ExprRef>, b: Option<&ExprRef>, seen: &mut HashSet<Pair>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => exprs_equal_guarded(a, b, seen),
        _ => false,
    }
}

pub(super) fn list_eq(a: &[ExprRef], b: &[ExprRef], seen: &mut HashSet<Pair>) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| exprs_equal_guarded(x, y, seen))
}

/// Structural value equality (Java
/// `objectsValueEquals` over the legacy ports'
/// `value_equals`/`item_equals`).
#[must_use]
pub fn expr_value_equals(a: &ExprRef, b: &ExprRef) -> bool {
    exprs_equal_guarded(a, b, &mut HashSet::new())
}

fn eq_group_a(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> Option<bool> {
    match (&a.kind, &b.kind) {
        (
            ExprKind::AssignLocal {
                reg: ra, value: va, ..
            },
            ExprKind::AssignLocal {
                reg: rb, value: vb, ..
            },
        ) => Some(ra == rb && opt_eq(va.as_ref(), vb.as_ref(), seen)),
        (
            ExprKind::Assign {
                target: ta,
                value: va,
                init_property: ia,
                ..
            },
            ExprKind::Assign {
                target: tb,
                value: vb,
                init_property: ib,
                ..
            },
        ) => Some(
            ia == ib && exprs_equal_guarded(ta, tb, seen) && opt_eq(va.as_ref(), vb.as_ref(), seen),
        ),
        (
            ExprKind::Binary {
                op: oa,
                left: la,
                right: ra,
                ..
            },
            ExprKind::Binary {
                op: ob,
                left: lb,
                right: rb,
                ..
            },
        ) => {
            Some(oa == ob && exprs_equal_guarded(la, lb, seen) && exprs_equal_guarded(ra, rb, seen))
        }
        (
            ExprKind::Unary {
                op: oa,
                operand: pa,
                ..
            },
            ExprKind::Unary {
                op: ob,
                operand: pb,
                ..
            },
        ) => Some(oa == ob && exprs_equal_guarded(pa, pb, seen)),
        (
            ExprKind::Coerce {
                value: va, ty: ta, ..
            },
            ExprKind::Coerce {
                value: vb, ty: tb, ..
            },
        )
        | (ExprKind::Convert { value: va, ty: ta }, ExprKind::Convert { value: vb, ty: tb }) => {
            Some(ta == tb && exprs_equal_guarded(va, vb, seen))
        }
        (
            ExprKind::Member {
                base: ba,
                display: da,
                dot: dta,
                name: na,
                ..
            },
            ExprKind::Member {
                base: bb,
                display: db,
                dot: dtb,
                name: nb,
                ..
            },
        ) => Some(
            da == db
                && dta == dtb
                && opt_eq(ba.as_ref(), bb.as_ref(), seen)
                && opt_eq(na.as_ref(), nb.as_ref(), seen),
        ),
        (
            ExprKind::Slot {
                slot_index: ia,
                scope: sa,
                ..
            },
            ExprKind::Slot {
                slot_index: ib,
                scope: sb,
                ..
            },
        ) => Some(ia == ib && opt_eq(sa.as_ref(), sb.as_ref(), seen)),
        (ExprKind::GetLex { raw: ra, .. }, ExprKind::GetLex { raw: rb, .. }) => Some(ra == rb),
        _ => None,
    }
}

fn eq_group_b(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> Option<bool> {
    match (&a.kind, &b.kind) {
        (
            ExprKind::Next {
                value: va,
                index: ia,
                obj: oa,
                ..
            },
            ExprKind::Next {
                value: vb,
                index: ib,
                obj: ob,
                ..
            },
        ) => {
            Some(va == vb && exprs_equal_guarded(ia, ib, seen) && exprs_equal_guarded(oa, ob, seen))
        }
        (ExprKind::HasNext { obj: oa, index: ia }, ExprKind::HasNext { obj: ob, index: ib }) => {
            Some(opt_eq(oa.as_ref(), ob.as_ref(), seen) && opt_eq(ia.as_ref(), ib.as_ref(), seen))
        }
        (
            ExprKind::Call {
                callee: ca,
                args: aa,
                ..
            },
            ExprKind::Call {
                callee: cb,
                args: ab,
                ..
            },
        )
        | (
            ExprKind::New {
                callee: ca,
                args: aa,
            },
            ExprKind::New {
                callee: cb,
                args: ab,
            },
        ) => Some(exprs_equal_guarded(ca, cb, seen) && list_eq(aa, ab, seen)),
        (
            ExprKind::CallMethod {
                receiver: ra,
                method: ma,
                args: aa,
            },
            ExprKind::CallMethod {
                receiver: rb,
                method: mb,
                args: ab,
            },
        ) => Some(ma == mb && exprs_equal_guarded(ra, rb, seen) && list_eq(aa, ab, seen)),
        (
            ExprKind::Index {
                base: ba,
                index: ia,
            },
            ExprKind::Index {
                base: bb,
                index: ib,
            },
        ) => Some(exprs_equal_guarded(ba, bb, seen) && exprs_equal_guarded(ia, ib, seen)),
        (
            ExprKind::Filter {
                object: oa,
                predicate: pa,
            },
            ExprKind::Filter {
                object: ob,
                predicate: pb,
            },
        ) => Some(exprs_equal_guarded(oa, ob, seen) && exprs_equal_guarded(pa, pb, seen)),
        (ExprKind::Paren(ea), ExprKind::Paren(eb))
        | (ExprKind::Delete { target: ea }, ExprKind::Delete { target: eb })
        | (ExprKind::CheckFilter { object: ea }, ExprKind::CheckFilter { object: eb })
        | (ExprKind::FindProperty { name: ea }, ExprKind::FindProperty { name: eb })
        | (ExprKind::GetVariable { name: ea, .. }, ExprKind::GetVariable { name: eb, .. }) => {
            Some(exprs_equal_guarded(ea, eb, seen))
        }
        (
            ExprKind::Conditional {
                cond: ca,
                then_: ta,
                else_: ea,
            },
            ExprKind::Conditional {
                cond: cb,
                then_: tb,
                else_: eb,
            },
        ) => Some(
            exprs_equal_guarded(ca, cb, seen)
                && exprs_equal_guarded(ta, tb, seen)
                && exprs_equal_guarded(ea, eb, seen),
        ),
        _ => None,
    }
}

pub(super) fn exprs_equal_guarded(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> bool {
    // Legacy `TemporaryItem`/`SetTemporaryItem` have
    // no equality override (identity default false
    // over cloned items): temp nodes never compare
    // equal.
    if matches!(a.kind, ExprKind::Temp { .. }) || matches!(b.kind, ExprKind::Temp { .. }) {
        return false;
    }
    // Legacy `LocalRegAVM2Item.item_equals`: register
    // only (computed values ignored).
    if let (ExprKind::Local { reg: ra, .. }, ExprKind::Local { reg: rb, .. }) = (&a.kind, &b.kind) {
        return ra == rb;
    }
    if !seen.insert((ptr(a), ptr(b))) {
        return true;
    }
    if let Some(r) = eq_group_a(a, b, seen) {
        return r;
    }
    if let Some(r) = eq_group_b(a, b, seen) {
        return r;
    }
    if let Some(r) = crate::ir::final_process::avm2::equal_groups::eq_group_c(a, b, seen) {
        return r;
    }
    if let Some(r) = crate::ir::final_process::avm2::equal_groups::eq_group_d(a, b, seen) {
        return r;
    }
    a.kind == b.kind
}
