// SPDX-License-Identifier: LGPL-3.0-or-later
//! `isDowncast`/`isAssignableTo` of `CoerceAVM2Item`
//! (split of `coerce_avm2_item` for the layout limit;
//! CoerceAVM2Item.java:154-209).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::{AbcIndexing, ClassIndexRec};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::and_or_items::AndItem;
use crate::graph::model::and_or_items::OrItem;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::type_item::TypeItem;

/// Whether coercing `value` to `type_item` is a
/// downcast (Java `isDowncast`, CoerceAVM2Item.java:154-182).
/// Documented adaptation: the class lookup tries the
/// local ABC position first, then the null-ABC name
/// scan (Java `findClass(valueType, null, null)` keys
/// on type+package only).
#[expect(clippy::expect_used, reason = "unit arena installed by callers")]
pub(crate) fn is_downcast(
    abc_index: Option<&AbcIndexing>,
    value: crate::graph::item_arena::ItemId,
    value_type: crate::graph::item_arena::ItemId,
    type_item: crate::graph::item_arena::ItemId,
    abc: Option<&Rc<Abc>>,
) -> bool {
    let Some(abc_index) = abc_index else {
        return false;
    };
    let Some(value_type_name_owned) = crate::graph::item_arena::with_item(value_type, |item| {
        item.as_any()
            .downcast_ref::<TypeItem>()
            .map(|t| t.full_type_name.clone())
    })
    .flatten() else {
        return false;
    };
    let Some(type_name_owned) = crate::graph::item_arena::with_item(type_item, |item| {
        item.as_any()
            .downcast_ref::<TypeItem>()
            .map(|t| t.full_type_name.clone())
    })
    .flatten() else {
        return false;
    };
    let not_coerced =
        crate::graph::item_arena::with_item(value, |item| item.get_not_coerced(value))
            .expect("unit arena installed");
    if crate::graph::unit_arena::must_rc(not_coerced)
        .as_any()
        .downcast_ref::<OrItem>()
        .is_some()
        || crate::graph::unit_arena::must_rc(not_coerced)
            .as_any()
            .downcast_ref::<AndItem>()
            .is_some()
        || crate::graph::unit_arena::must_rc(not_coerced)
            .as_any()
            .downcast_ref::<TernarOpItem>()
            .is_some()
    {
        // AS3 gives them any type.
        return false;
    }
    let type_name = &type_name_owned;
    let value_type_name = &value_type_name_owned;
    if type_name == value_type_name || type_name.to_raw_string() == "Object" {
        return false;
    }
    if value_type_name.to_raw_string() == "Class" {
        // `new` on a Class value gives any type.
        return false;
    }
    if value_type_name.to_raw_string() == "Object" {
        return true;
    }
    let abc_pos = abc.and_then(|abc| abc_index.abc_pos_of(abc));
    let value_type_str = value_type_name.to_string();
    let Some(ci) = abc_index
        .find_class(&value_type_str, abc_pos, None)
        .or_else(|| abc_index.find_class(&value_type_str, None, None))
        .cloned()
    else {
        return false;
    };
    let mut visited = HashSet::new();
    let assignable = is_assignable_to(abc_index, &ci, type_name, &mut visited);
    assignable == Some(false)
}

/// Whether a class is a type or one of its subtypes
/// (Java `isAssignableTo`, CoerceAVM2Item.java:191-209);
/// `None` = part of the hierarchy unknown. The
/// visited set keys on `(abc_pos, index)` (Java
/// `ClassIndex` equality also compares parent/script).
fn is_assignable_to(
    abc_index: &AbcIndexing,
    ci: &ClassIndexRec,
    type_name: &DottedChain,
    visited: &mut HashSet<(usize, usize)>,
) -> Option<bool> {
    if !visited.insert((ci.abc_pos, ci.index)) {
        return Some(false);
    }
    let abc_rc = abc_index.abcs().get(ci.abc_pos)?.clone();
    let instance = abc_rc.instances.get(ci.index)?;
    let pool = Avm2ConstantPool::new(abc_rc.clone());
    let own_name = pool.multiname_get_name_with_namespace(
        i32::try_from(instance.name).unwrap_or(0),
        &HashSet::new(),
        false,
    );
    if *type_name == own_name {
        return Some(true);
    }
    let mut supers: Vec<u32> = Vec::new();
    if instance.super_name > 0 {
        supers.push(instance.super_name);
    }
    supers.extend(instance.interfaces.iter().copied());
    let mut unknown = false;
    for sup in supers {
        let super_name = pool.multiname_get_name_with_namespace(
            i32::try_from(sup).unwrap_or(0),
            &HashSet::new(),
            false,
        );
        if *type_name == super_name {
            return Some(true);
        }
        let super_str = super_name.to_string();
        let Some(sci) = abc_index
            .find_class(&super_str, Some(ci.abc_pos), None)
            .or_else(|| abc_index.find_class(&super_str, None, None))
            .cloned()
        else {
            unknown = true;
            continue;
        };
        match is_assignable_to(abc_index, &sci, type_name, visited) {
            None => unknown = true,
            Some(true) => return Some(true),
            Some(false) => {}
        }
    }
    if unknown { None } else { Some(false) }
}
