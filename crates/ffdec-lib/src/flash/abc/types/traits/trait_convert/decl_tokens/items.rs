// SPDX-License-Identifier: LGPL-3.0-or-later
//! Legacy AVM2 declaration-item token bridges (slotconst/class
//! items used inside converted initializer bodies).

use genco_as3::Tokens;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use crate::graph::model::local_data::LocalData;

/// Tokens for a `TraitSlotConstAvm2Item` declaration item
/// (visibility gate + fabricated `ConvertData`).
#[must_use]
pub fn slot_const_item_tokens(
    item: &crate::flash::abc::avm2::model::trait_slot_const_avm2_item::TraitSlotConstAvm2Item,
    local_data: &LocalData,
    indexing: &AbcIndexing,
) -> Tokens {
    let Some(abc) = &local_data.abc else {
        return Tokens::new();
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let name_index = i32::try_from(item.trait_.name).unwrap_or(0);
    let hide_skin_parts = item.is_static
        && item.trait_.tag() == 0
        && pool.multiname_get_name(
            name_index,
            &std::collections::HashSet::new(),
            &[],
            true,
            true,
        ) == "_skinParts"
        && pool.multiname_simple_namespace_kind(name_index) == 5;
    if hide_skin_parts {
        return Tokens::new();
    }
    let mut convert_data = ConvertData::new();
    if let Some(value) = &item.assigned_value {
        convert_data.put_assigned_value(
            crate::flash::abc::types::convert_data::TraitKey::of(&item.trait_),
            crate::flash::abc::types::assigned_value::AssignedValue::new(
                None,
                value.clone_box(),
                item.initializer,
                item.method_index,
            ),
        );
    }
    let inside_interface = item.class_index > -1
        && abc
            .instances
            .get(usize::try_from(item.class_index).unwrap_or(usize::MAX))
            .is_some_and(|instance| instance.flags & 0x04 != 0);
    let mut generated = GeneratedNamespaces::new();
    super::slotconst::slot_const_tokens(
        abc,
        indexing,
        &item.trait_,
        &convert_data,
        local_data.swf_version,
        item.is_static,
        item.class_index,
        item.script_index,
        inside_interface,
        &local_data.fully_qualified_names,
        &mut generated,
    )
}

/// Text for a `ClassAvm2Item` (Java `appendTo`).
#[must_use]
pub fn class_item_text(
    item: &crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item,
    local_data: &LocalData,
) -> Option<String> {
    if let Some(chain) = &item.class_name_as_str {
        if local_data.fully_qualified_names.contains(chain) {
            return Some(chain.to_raw_string());
        }
        return Some(chain.get_last().to_string());
    }
    if let Some(index) = item.class_name_index
        && let Some(constants) = local_data.constants_avm2.as_deref()
    {
        return Some(constants.multiname_get_name(
            index,
            &local_data.used_deobfuscations,
            &local_data.fully_qualified_names,
            false,
            true,
        ));
    }
    None
}
