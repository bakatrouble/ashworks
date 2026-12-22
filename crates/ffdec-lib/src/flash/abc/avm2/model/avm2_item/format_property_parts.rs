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

use super::format_property::get_shadowed_trait_qualifier;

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
    ItemTokens::literal_as3(&format!("{qualifier_toks}{name_toks}"))
}
