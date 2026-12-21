// SPDX-License-Identifier: LGPL-3.0-or-later
//! Identity-walk ports (split of `format_property`):
//! Java `AVM2Item.isIdentical` reference unwrapping
//! through local registers / duplicates, the shared
//! `same_item_object` identity predicate, and the
//! `mustStayIntact1/2` statics. See `format_property`
//! for the `mustStayIntact*` deferral note.

use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

/// Result of an identity unwrap: a reference borrowed
/// from the input item's own graph (no arena step was
/// taken, so allocation identity is exact), or an owned
/// arena slot handle (at least one id step was taken).
pub(crate) enum Unwrapped<'a> {
    Borrowed(&'a dyn GraphTargetItem),
    Owned(crate::graph::item_arena::ItemRc),
}

impl Unwrapped<'_> {
    pub(crate) fn as_dyn(&self) -> &dyn GraphTargetItem {
        match self {
            Unwrapped::Borrowed(r) => *r,
            Unwrapped::Owned(rc) => &***rc,
        }
    }
}

/// Gets through duplicate items by reference (Java
/// `getThroughDuplicate` for the wrapper items that
/// override it: `DuplicateItem`, `DuplicateSourceItem`,
/// `PushItem`, `SetTemporaryItem`, `TemporaryItem` —
/// each delegates to its wrapped value).
#[expect(clippy::expect_used, reason = "holder was just assigned above")]
pub(crate) fn through_duplicate_ref(item: &dyn GraphTargetItem) -> Unwrapped<'_> {
    let mut holder: Option<crate::graph::item_arena::ItemRc> = None;
    let mut current: &dyn GraphTargetItem = item;
    loop {
        let next = current
            .as_any()
            .downcast_ref::<DuplicateItem>()
            .and_then(DuplicateItem::value)
            .or_else(|| {
                current
                    .as_any()
                    .downcast_ref::<DuplicateSourceItem>()
                    .and_then(DuplicateSourceItem::value)
            })
            .or_else(|| {
                current
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(PushItem::value)
            })
            .or_else(|| {
                current
                    .as_any()
                    .downcast_ref::<SetTemporaryItem>()
                    .and_then(SetTemporaryItem::value)
            })
            .or_else(|| {
                current
                    .as_any()
                    .downcast_ref::<TemporaryItem>()
                    .and_then(TemporaryItem::value)
            });
        match next {
            Some(inner_id) => {
                let Some(rc) = crate::graph::item_arena::item_rc(inner_id) else {
                    break;
                };
                holder = Some(rc);
                current = &***holder.as_ref().expect("just set");
            }
            None => break,
        }
    }
    match holder {
        Some(rc) => Unwrapped::Owned(rc),
        None => Unwrapped::Borrowed(item),
    }
}

/// Unwraps a local-register chain by reference (Java
/// `isIdentical` / `compareSame` loops:
/// `computedValue.getThroughNotCompilable()
/// .getThroughDuplicate()` while the item is a
/// `LocalRegAVM2Item` with a computed value).
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
fn reg_step(current: &dyn GraphTargetItem) -> Option<Unwrapped<'_>> {
    let reg = current.as_any().downcast_ref::<LocalRegAvm2Item>()?;
    let computed = reg.computed_value.as_ref()?;
    let surrogate = *computed;
    match crate::graph::item_arena::with_item(*computed, |item| {
        item.get_through_not_compilable(surrogate)
    })
    .expect("unit arena installed")
    {
        None => {
            let computed_rc = crate::graph::unit_arena::must_rc(*computed);
            Some(match through_duplicate_ref(&**computed_rc) {
                Unwrapped::Borrowed(_) => Unwrapped::Owned(computed_rc),
                Unwrapped::Owned(rc) => Unwrapped::Owned(rc),
            })
        }
        Some(through) if through == surrogate => {
            let computed_rc = crate::graph::unit_arena::must_rc(*computed);
            Some(match through_duplicate_ref(&**computed_rc) {
                Unwrapped::Borrowed(_) => Unwrapped::Owned(computed_rc),
                Unwrapped::Owned(rc) => Unwrapped::Owned(rc),
            })
        }
        Some(through) => {
            let through_rc = crate::graph::unit_arena::must_rc(through);
            match through_duplicate_ref(&**through_rc) {
                Unwrapped::Borrowed(_) => Some(Unwrapped::Owned(through_rc)),
                Unwrapped::Owned(rc) => Some(Unwrapped::Owned(rc)),
            }
        }
    }
}

pub(crate) fn unwrap_local_reg_chain_ref<'a>(item: Unwrapped<'a>) -> Unwrapped<'a> {
    let mut result: Unwrapped<'a> = item;
    loop {
        let next = match &result {
            Unwrapped::Borrowed(r) => reg_step(*r),
            Unwrapped::Owned(rc) => match reg_step(&***rc) {
                // An arena step was already taken; a borrowed
                // endpoint cannot outlive the slot borrow, so
                // materialize it (the documented
                // clone-identity limitation).
                Some(Unwrapped::Borrowed(_)) => Some(Unwrapped::Owned(rc.clone())),
                Some(Unwrapped::Owned(rc2)) => Some(Unwrapped::Owned(rc2)),
                None => None,
            },
        };
        match next {
            Some(n) => result = n,
            None => break,
        }
    }
    result
}

/// Whether two item references denote the same object
/// (Java `==`): compares data pointers only — fat
/// `ptr::eq` would also compare vtables, which differ
/// across trait-object lifetimes for the same allocation.
pub(crate) fn same_item_object(a: &dyn GraphTargetItem, b: &dyn GraphTargetItem) -> bool {
    std::ptr::from_ref(a).cast::<()>() == std::ptr::from_ref(b).cast::<()>()
}

/// Java `AVM2Item.isIdentical`: unwraps both sides
/// through local registers (the other side additionally
/// through duplicates first — Java asymmetry preserved)
/// and compares by identity. In the port, identity is
/// the data pointer of the unwrapped references, so
/// cloned items compare unequal (port-wide clone
/// limitation).
#[must_use]
pub fn items_are_identical(this_item: &dyn GraphTargetItem, other: &dyn GraphTargetItem) -> bool {
    let a = unwrap_local_reg_chain_ref(Unwrapped::Borrowed(this_item));
    let b = unwrap_local_reg_chain_ref(through_duplicate_ref(other));
    same_item_object(a.as_dyn(), b.as_dyn())
}

/// Whether the target must stay intact (Java
/// `mustStayIntact1`): unwraps coercion, then checks
/// `ExceptionAVM2Item`.
#[must_use]
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub fn must_stay_intact1(target: crate::graph::item_arena::ItemId) -> bool {
    use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;

    let uncoerced =
        crate::graph::item_arena::with_item(target, |item| item.get_not_coerced(target))
            .expect("unit arena installed");
    crate::graph::unit_arena::must_rc(uncoerced)
        .as_any()
        .downcast_ref::<ExceptionAvm2Item>()
        .is_some()
}

/// Whether the target must stay intact (Java
/// `mustStayIntact2`): unwraps coercion, then checks
/// `NextValueAVM2Item`/`NextNameAVM2Item`.
#[must_use]
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub fn must_stay_intact2(target: crate::graph::item_arena::ItemId) -> bool {
    use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
    use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;

    let uncoerced =
        crate::graph::item_arena::with_item(target, |item| item.get_not_coerced(target))
            .expect("unit arena installed");
    let uncoerced_rc = crate::graph::unit_arena::must_rc(uncoerced);
    let any = uncoerced_rc.as_any();
    any.downcast_ref::<NextValueAvm2Item>().is_some()
        || any.downcast_ref::<NextNameAvm2Item>().is_some()
}
