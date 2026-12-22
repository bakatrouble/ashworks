// SPDX-License-Identifier: LGPL-3.0-or-later
//! Identity-walk ports (split of `format_property`):
//! Java `AVM2Item.isIdentical` reference unwrapping
//! through local registers / duplicates, the shared
//! `same_item_object` identity predicate, and the
//! `mustStayIntact1/2` statics. See `format_property`
//! for the `mustStayIntact*` deferral note.

use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

/// Gets through duplicate items by arena id (Java
/// `getThroughDuplicate` for the wrapper items that
/// override it: `DuplicateItem`, `DuplicateSourceItem`,
/// `PushItem`, `SetTemporaryItem`, `TemporaryItem` —
/// each delegates to its wrapped value).
#[must_use]
pub(crate) fn through_duplicate_id(
    item: crate::graph::item_arena::ItemId,
) -> crate::graph::item_arena::ItemId {
    let mut current = item;
    loop {
        let next = crate::graph::item_arena::with_item(current, |item| {
            item.as_any()
                .downcast_ref::<DuplicateItem>()
                .and_then(DuplicateItem::value)
                .or_else(|| {
                    item.as_any()
                        .downcast_ref::<DuplicateSourceItem>()
                        .and_then(DuplicateSourceItem::value)
                })
                .or_else(|| {
                    item.as_any()
                        .downcast_ref::<PushItem>()
                        .and_then(PushItem::value)
                })
                .or_else(|| {
                    item.as_any()
                        .downcast_ref::<SetTemporaryItem>()
                        .and_then(SetTemporaryItem::value)
                })
                .or_else(|| {
                    item.as_any()
                        .downcast_ref::<TemporaryItem>()
                        .and_then(TemporaryItem::value)
                })
        })
        .flatten();
        match next {
            Some(inner_id) => current = inner_id,
            None => break,
        }
    }
    current
}

/// Unwraps one local-register step by arena id (Java
/// `isIdentical` / `compareSame` loops:
/// `computedValue.getThroughNotCompilable()
/// .getThroughDuplicate()` while the item is a
/// `LocalRegAVM2Item` with a computed value).
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
fn reg_step_id(
    current: crate::graph::item_arena::ItemId,
) -> Option<crate::graph::item_arena::ItemId> {
    let computed = crate::graph::item_arena::with_item(current, |item| {
        item.as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .and_then(|reg| reg.computed_value)
    })
    .flatten()?;
    match crate::graph::item_arena::with_item(computed, |item| {
        item.get_through_not_compilable(computed)
    })
    .expect("unit arena installed")
    {
        None => Some(through_duplicate_id(computed)),
        Some(through) if through == computed => Some(through_duplicate_id(computed)),
        Some(through) => Some(through_duplicate_id(through)),
    }
}

/// Unwraps a local-register chain by arena id.
#[must_use]
pub(crate) fn unwrap_local_reg_chain_id(
    item: crate::graph::item_arena::ItemId,
) -> crate::graph::item_arena::ItemId {
    let mut current = item;
    while let Some(next) = reg_step_id(current) {
        current = next;
    }
    current
}

/// Java `AVM2Item.isIdentical`: unwraps both sides
/// through local registers (the other side additionally
/// through duplicates first — Java asymmetry preserved)
/// and compares by arena identity (same slot). Cloned
/// subtrees live in distinct slots and compare unequal
/// (the documented clone-identity limitation).
#[must_use]
pub fn items_are_identical(
    this_item: crate::graph::item_arena::ItemId,
    other: crate::graph::item_arena::ItemId,
) -> bool {
    unwrap_local_reg_chain_id(this_item) == unwrap_local_reg_chain_id(through_duplicate_id(other))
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
