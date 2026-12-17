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

/// Gets through duplicate items by reference (Java
/// `getThroughDuplicate` for the wrapper items that
/// override it: `DuplicateItem`, `DuplicateSourceItem`,
/// `PushItem`, `SetTemporaryItem`, `TemporaryItem` —
/// each delegates to its wrapped value).
pub(crate) fn through_duplicate_ref(mut item: &dyn GraphTargetItem) -> &dyn GraphTargetItem {
    loop {
        let next = item
            .as_any()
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
            });
        match next {
            Some(inner) => item = inner,
            None => break item,
        }
    }
}

/// Unwraps a local-register chain by reference (Java
/// `isIdentical` / `compareSame` loops:
/// `computedValue.getThroughNotCompilable()
/// .getThroughDuplicate()` while the item is a
/// `LocalRegAVM2Item` with a computed value).
pub(crate) fn unwrap_local_reg_chain_ref(mut item: &dyn GraphTargetItem) -> &dyn GraphTargetItem {
    loop {
        let Some(reg) = item.as_any().downcast_ref::<LocalRegAvm2Item>() else {
            break item;
        };
        let Some(computed) = &reg.computed_value else {
            break item;
        };
        let through = computed
            .get_through_not_compilable()
            .unwrap_or_else(|| computed.as_ref());
        item = through_duplicate_ref(through);
    }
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
    let ti_name = unwrap_local_reg_chain_ref(this_item);
    let ti_name2 = unwrap_local_reg_chain_ref(through_duplicate_ref(other));
    same_item_object(ti_name, ti_name2)
}

/// Whether the target must stay intact (Java
/// `mustStayIntact1`): unwraps coercion, then checks
/// `ExceptionAVM2Item`.
#[must_use]
pub fn must_stay_intact1(target: &dyn GraphTargetItem) -> bool {
    use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;

    let uncoerced = target.get_not_coerced();
    uncoerced
        .as_ref()
        .as_any()
        .downcast_ref::<ExceptionAvm2Item>()
        .is_some()
}

/// Whether the target must stay intact (Java
/// `mustStayIntact2`): unwraps coercion, then checks
/// `NextValueAVM2Item`/`NextNameAVM2Item`.
#[must_use]
pub fn must_stay_intact2(target: &dyn GraphTargetItem) -> bool {
    use crate::flash::abc::avm2::model::next_name_avm2_item::NextNameAvm2Item;
    use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;

    let uncoerced = target.get_not_coerced();
    let any = uncoerced.as_ref().as_any();
    any.downcast_ref::<NextValueAvm2Item>().is_some()
        || any.downcast_ref::<NextNameAvm2Item>().is_some()
}
