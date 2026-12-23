// SPDX-License-Identifier: LGPL-3.0-or-later
//! Empty-object branch of
//! `format_property::format_property_tokens` (split
//! for the layout limit).

use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::with_item;

use super::{find_method_class, has_trait_named, is_initializer, method_needs_activation};

/// Empty-object branch of
/// `format_property::format_property_tokens`.
pub(super) fn empty_property_tokens(
    local_data: &LocalData,
    effective_rc: &ItemRc,
    effective_name: ItemId,
    is_static: bool,
) -> ItemTokens {
    let mut parent_type: Option<TypeItem> = None;
    if local_data.class_index > -1
        && let (Some(abc), Some(constants)) = (&local_data.abc, &local_data.constants_avm2)
        && let Some(instance) = usize::try_from(local_data.class_index)
            .ok()
            .and_then(|idx| abc.instances.get(idx))
    {
        let instance_name_index = i32::try_from(instance.name).unwrap_or(i32::MAX);
        let chain = constants.multiname_get_name_with_namespace(
            instance_name_index,
            &local_data.used_deobfuscations,
            false,
        );
        parent_type = Some(TypeItem::from_chain(chain));
    }
    let qualifier_toks: String = get_shadowed_trait_qualifier(local_data, effective_name)
        .map_or_else(String::new, |qualifier| format!("{qualifier}."));
    // Java casts here for the name; unreachable when
    // `empty` came from a findproperty chain. Defensive
    // plain printing where Java would throw.
    let name_toks: String = if let Some(full) = effective_rc
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
    {
        full.tokens_full(local_data, false, parent_type.as_ref(), is_static)
            .render_as3()
    } else {
        effective_rc.tokens(local_data).render_as3()
    };
    ItemTokens::as3_expr(ItemTokens::as3_parsed(&format!(
        "{qualifier_toks}{name_toks}"
    )))
}

/// Shadowed-trait qualifier (Java
/// `getShadowedTraitQualifier`): `"this"`, the class
/// name, or `None` when no qualification is needed.
pub(super) fn get_shadowed_trait_qualifier(
    local_data: &LocalData,
    property_name: ItemId,
) -> Option<String> {
    with_item(property_name, |property_name| {
        get_shadowed_trait_qualifier_inner(local_data, property_name)
    })
    .flatten()
}

fn get_shadowed_trait_qualifier_inner<T: GraphTargetItem + ?Sized>(
    local_data: &LocalData,
    property_name: &T,
) -> Option<String> {
    let full = property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()?;
    let abc = local_data.abc.as_ref()?;
    let constants = local_data.constants_avm2.as_ref()?;
    let body = local_data.call_stack.last()?;
    // In an activation, the scope chain finds the local
    // variable itself.
    if method_needs_activation(abc, body.method) {
        return None;
    }
    let multiname_index = full.multiname_index;
    if multiname_index <= 0 || multiname_index >= constants.get_multiname_count() {
        return None;
    }
    let name_index = constants.multiname_name_index(multiname_index);
    if name_index <= 0 {
        return None;
    }
    let name = constants.get_string(name_index);
    if !local_data
        .local_reg_names
        .values()
        .any(|value| *value == name)
    {
        return None;
    }
    if is_initializer(abc, body.method) {
        // Flex names registers of the static code like
        // the static vars it sets.
        return None;
    }
    let class_index = if local_data.class_index > -1 {
        local_data.class_index
    } else {
        find_method_class(abc, body.method)
    };
    if class_index < 0 {
        return None;
    }
    let class_idx = usize::try_from(class_index).ok()?;
    if abc
        .instances
        .get(class_idx)
        .is_some_and(|instance| has_trait_named(abc, &instance.traits, &name))
    {
        return Some("this".to_string());
    }
    if abc
        .classes
        .get(class_idx)
        .is_some_and(|class| has_trait_named(abc, &class.traits, &name))
    {
        let instance = abc.instances.get(class_idx)?;
        let instance_name_index = i32::try_from(instance.name).unwrap_or(i32::MAX);
        return Some(constants.multiname_name(instance_name_index));
    }
    None
}
