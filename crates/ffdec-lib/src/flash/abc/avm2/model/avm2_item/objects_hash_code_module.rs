// SPDX-License-Identifier: LGPL-3.0-or-later
//! `objects_hash_code` split from `avm2_item` (Java
//! `Objects.hashCode` dispatch over hashCode-owning
//! item types; see the doc comment on the function).

use crate::flash::abc::avm2::model::null_avm2_item::java_hash_code;
use crate::flash::abc::avm2::model::undefined_avm2_item::java_hash_code as undefined_avm2_item_java_hash_code;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;

/// Java `Objects.hashCode(item)` for the ported item
/// types that define `hashCode`: `None` hashes to 0 and
/// types without a Java `hashCode` override fall back
/// to their precedence (documented approximation,
/// following the `BinaryOpItemBase` precedent; parity
/// only, not used for Rust hashing by callers that
/// require Java-exact identity hashes).
#[must_use]
pub(crate) fn objects_hash_code(item: Option<ItemId>) -> i32 {
    let Some(item_id) = item else {
        return 0;
    };
    with_item(item_id, |item| objects_hash_code_inner(Some(item))).unwrap_or_default()
}

#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn objects_hash_code_inner<T: GraphTargetItem + ?Sized>(item: Option<&T>) -> i32 {
    use super::super::apply_type_avm2_item::ApplyTypeAvm2Item;
    use super::super::boolean_avm2_item::BooleanAvm2Item;
    use super::super::call_avm2_item::CallAvm2Item;
    use super::super::construct_avm2_item::ConstructAvm2Item;
    use super::super::construct_prop_avm2_item::ConstructPropAvm2Item;
    use super::super::construct_super_avm2_item::ConstructSuperAvm2Item;
    use super::super::dec_local_avm2_item::DecLocalAvm2Item;
    use super::super::decrement_avm2_item::DecrementAvm2Item;
    use super::super::double_value_avm2_item::DoubleValueAvm2Item;
    use super::super::find_property_avm2_item::FindPropertyAvm2Item;
    use super::super::full_multiname_avm2_item::FullMultinameAvm2Item;
    use super::super::inc_local_avm2_item::IncLocalAvm2Item;
    use super::super::increment_avm2_item::IncrementAvm2Item;
    use super::super::integer_value_avm2_item::IntegerValueAvm2Item;
    use super::super::local_reg_avm2_item::LocalRegAvm2Item;
    use super::super::new_array_avm2_item::NewArrayAvm2Item;
    use super::super::new_function_avm2_item::NewFunctionAvm2Item;
    use super::super::new_object_avm2_item::NewObjectAvm2Item;
    use super::super::next_name_avm2_item::NextNameAvm2Item;
    use super::super::next_value_avm2_item::NextValueAvm2Item;
    use super::super::null_avm2_item::NullAvm2Item;
    use super::super::post_decrement_avm2_item::PostDecrementAvm2Item;
    use super::super::post_increment_avm2_item::PostIncrementAvm2Item;
    use super::super::string_avm2_item::StringAvm2Item;
    use super::super::undefined_avm2_item::UndefinedAvm2Item;

    let Some(item) = item else {
        return 0;
    };
    let any = item.as_any();
    if let Some(value) = any.downcast_ref::<BooleanAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<StringAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<IntegerValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<DoubleValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<LocalRegAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<FullMultinameAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<FindPropertyAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ApplyTypeAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NextNameAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NextValueAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<CallAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructPropAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<ConstructSuperAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewArrayAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewFunctionAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<NewObjectAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<PostIncrementAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<PostDecrementAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<IncLocalAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<DecLocalAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<IncrementAvm2Item>() {
        return value.java_hash_code();
    }
    if let Some(value) = any.downcast_ref::<DecrementAvm2Item>() {
        return value.java_hash_code();
    }
    if any.downcast_ref::<NullAvm2Item>().is_some() {
        return java_hash_code();
    }
    if any.downcast_ref::<UndefinedAvm2Item>().is_some() {
        return undefined_avm2_item_java_hash_code();
    }
    item.get_precedence()
}
