// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared helpers for the executing (call) package:
//! method-name resolution (Java
//! `getMethodInfo().get(i).getName(constants)`, inlined
//! per Java file) and the TemporaryItem/FindProperty
//! unwrap (duplicated verbatim in CallPropertyIns and
//! CallPropVoidIns upstream).

use crate::graph::graph_target_item::GraphTargetItem;

use super::InsTranslateCtx;

/// Resolved method name (Java
/// `localData.getMethodInfo().get(methodIndex)
/// .getName(localData.getConstants())`); empty string
/// when the ABC/method/constants are unavailable (Java
/// throws in those cases).
#[must_use]
pub fn method_name_of(ctx: &InsTranslateCtx, method_index: i32) -> String {
    let Some(abc) = ctx.local_data.abc.as_deref() else {
        return String::new();
    };
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    else {
        return String::new();
    };
    let name_index = i32::try_from(method.name).unwrap_or(i32::MAX);
    ctx.local_data
        .constants_avm2
        .as_ref()
        .map_or_else(String::new, |constants| {
            constants.multiname_get_name(
                name_index,
                &ctx.local_data.used_deobfuscations,
                &ctx.local_data.fully_qualified_names,
                false,
                false,
            )
        })
}

/// Java `getMultinameRequiredStackSize(abc.constants,
/// idx)` (adapter rebuilt from the ABC).
#[must_use]
pub fn multiname_stack_extra(abc: Option<&abc::structured::Abc>, multiname_index: i32) -> i32 {
    match abc {
        Some(abc) => {
            let constants = crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(
                std::rc::Rc::new(abc.clone()),
            );
            super::multiname_required_stack_size(&constants, multiname_index)
        }
        None => 0,
    }
}

/// Java TemporaryItem unwrap (CallPropertyIns /
/// CallPropVoidIns): when `obj` is a TemporaryItem
/// wrapping a FindProperty item and the output holds the
/// matching SetTemporaryItem, remove it and use the
/// wrapped value as the object.
pub fn unwrap_temporary_find_property(
    ctx: &mut InsTranslateCtx,
    obj: Box<dyn GraphTargetItem>,
) -> Box<dyn GraphTargetItem> {
    use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
    use crate::graph::model::set_temporary_item::SetTemporaryItem;
    use crate::graph::model::temporary_item::TemporaryItem;

    let Some(temp) = obj.as_any().downcast_ref::<TemporaryItem>() else {
        return obj;
    };
    let temp_index = temp.temp_index;
    let Some(value) = temp
        .base()
        .value
        .as_ref()
        .filter(|value| {
            value
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .map(|value| value.clone_box())
    else {
        return obj;
    };
    for index in (0..ctx.output.len()).rev() {
        if let Some(set_temp) = ctx
            .output
            .get(index)
            .and_then(|item| item.as_any().downcast_ref::<SetTemporaryItem>())
            && set_temp.temp_index == temp_index
        {
            ctx.output.remove(index);
            return value;
        }
    }
    obj
}
