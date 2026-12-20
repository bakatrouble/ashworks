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

use super::{ExprKind, ExprRef};

type Pair = (usize, usize);

fn ptr(expr: &ExprRef) -> usize {
    Rc::as_ptr(expr).cast::<()>() as usize
}

fn opt_eq(a: Option<&ExprRef>, b: Option<&ExprRef>, seen: &mut HashSet<Pair>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => eq_inner(a, b, seen),
        _ => false,
    }
}

fn list_eq(a: &[ExprRef], b: &[ExprRef], seen: &mut HashSet<Pair>) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| eq_inner(x, y, seen))
}

/// Structural value equality (Java
/// `objectsValueEquals` over the legacy ports'
/// `value_equals`/`item_equals`).
#[must_use]
pub fn expr_value_equals(a: &ExprRef, b: &ExprRef) -> bool {
    eq_inner(a, b, &mut HashSet::new())
}

#[expect(
    clippy::too_many_lines,
    reason = "per-kind legacy item_equals mirror kept as one dispatch table"
)]
fn eq_inner(a: &ExprRef, b: &ExprRef, seen: &mut HashSet<Pair>) -> bool {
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
    match (&a.kind, &b.kind) {
        (
            ExprKind::AssignLocal {
                reg: ra, value: va, ..
            },
            ExprKind::AssignLocal {
                reg: rb, value: vb, ..
            },
        ) => ra == rb && opt_eq(va.as_ref(), vb.as_ref(), seen),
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
        ) => ia == ib && eq_inner(ta, tb, seen) && opt_eq(va.as_ref(), vb.as_ref(), seen),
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
        ) => oa == ob && eq_inner(la, lb, seen) && eq_inner(ra, rb, seen),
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
        ) => oa == ob && eq_inner(pa, pb, seen),
        (
            ExprKind::Coerce {
                value: va, ty: ta, ..
            },
            ExprKind::Coerce {
                value: vb, ty: tb, ..
            },
        )
        | (ExprKind::Convert { value: va, ty: ta }, ExprKind::Convert { value: vb, ty: tb }) => {
            ta == tb && eq_inner(va, vb, seen)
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
        ) => {
            da == db
                && dta == dtb
                && opt_eq(ba.as_ref(), bb.as_ref(), seen)
                && opt_eq(na.as_ref(), nb.as_ref(), seen)
        }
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
        ) => ia == ib && opt_eq(sa.as_ref(), sb.as_ref(), seen),
        (ExprKind::GetLex { raw: ra, .. }, ExprKind::GetLex { raw: rb, .. }) => ra == rb,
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
        ) => va == vb && eq_inner(ia, ib, seen) && eq_inner(oa, ob, seen),
        (ExprKind::HasNext { obj: oa, index: ia }, ExprKind::HasNext { obj: ob, index: ib }) => {
            opt_eq(oa.as_ref(), ob.as_ref(), seen) && opt_eq(ia.as_ref(), ib.as_ref(), seen)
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
        ) => eq_inner(ca, cb, seen) && list_eq(aa, ab, seen),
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
        ) => ma == mb && eq_inner(ra, rb, seen) && list_eq(aa, ab, seen),
        (
            ExprKind::Index {
                base: ba,
                index: ia,
            },
            ExprKind::Index {
                base: bb,
                index: ib,
            },
        ) => eq_inner(ba, bb, seen) && eq_inner(ia, ib, seen),
        (
            ExprKind::Filter {
                object: oa,
                predicate: pa,
            },
            ExprKind::Filter {
                object: ob,
                predicate: pb,
            },
        ) => eq_inner(oa, ob, seen) && eq_inner(pa, pb, seen),
        (ExprKind::Paren(ea), ExprKind::Paren(eb))
        | (ExprKind::Delete { target: ea }, ExprKind::Delete { target: eb })
        | (ExprKind::CheckFilter { object: ea }, ExprKind::CheckFilter { object: eb })
        | (ExprKind::FindProperty { name: ea }, ExprKind::FindProperty { name: eb })
        | (ExprKind::GetVariable { name: ea, .. }, ExprKind::GetVariable { name: eb, .. }) => {
            eq_inner(ea, eb, seen)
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
        ) => eq_inner(ca, cb, seen) && eq_inner(ta, tb, seen) && eq_inner(ea, eb, seen),
        (ExprKind::Comma(aa), ExprKind::Comma(ab))
        | (ExprKind::ArrayLit(aa), ExprKind::ArrayLit(ab)) => list_eq(aa, ab, seen),
        (ExprKind::ObjectLit(pa), ExprKind::ObjectLit(pb)) => {
            pa.len() == pb.len()
                && pa.iter().zip(pb.iter()).all(|(x, y)| {
                    x.name_paren == y.name_paren
                        && eq_inner(&x.name, &y.name, seen)
                        && eq_inner(&x.value, &y.value, seen)
                })
        }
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
        ) => ia == ib && na == nb && eq_inner(va, vb, seen),
        (
            ExprKind::ApplyType {
                object: oa,
                params: pa,
            },
            ExprKind::ApplyType {
                object: ob,
                params: pb,
            },
        ) => eq_inner(oa, ob, seen) && list_eq(pa, pb, seen),
        (
            ExprKind::Descendants {
                object: oa,
                name: na,
            },
            ExprKind::Descendants {
                object: ob,
                name: nb,
            },
        ) => eq_inner(oa, ob, seen) && eq_inner(na, nb, seen),
        (
            ExprKind::SuperMember {
                prefix: pa,
                name: na,
            },
            ExprKind::SuperMember {
                prefix: pb,
                name: nb,
            },
        ) => opt_eq(pa.as_ref(), pb.as_ref(), seen) && eq_inner(na, nb, seen),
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
        ) => {
            opt_eq(pa.as_ref(), pb.as_ref(), seen)
                && eq_inner(na, nb, seen)
                && list_eq(aa, ab, seen)
        }
        (
            ExprKind::SuperConstruct {
                prefix: pa,
                args: aa,
            },
            ExprKind::SuperConstruct {
                prefix: pb,
                args: ab,
            },
        ) => opt_eq(pa.as_ref(), pb.as_ref(), seen) && list_eq(aa, ab, seen),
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
        ) => qa == qb && na == nb && eq_inner(mua, mub, seen),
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
        ) => {
            ta == tb
                && opt_eq(na.as_ref(), nb.as_ref(), seen)
                && opt_eq(nsa.as_ref(), nsb.as_ref(), seen)
        }
        (ExprKind::This { display: da, .. }, ExprKind::This { display: db, .. }) => da == db,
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
        ) => va == vb && ta == tb && ca == cb,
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
        ) => ma == mb && sa == sb && ca == cb,
        (ExprKind::Pop(pa, _), ExprKind::Pop(pb, _)) => opt_eq(pa.as_ref(), pb.as_ref(), seen),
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
        ) => na == nb && ra == rb,
        _ => a.kind == b.kind,
    }
}
