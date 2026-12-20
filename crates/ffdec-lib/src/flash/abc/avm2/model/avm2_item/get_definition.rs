// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct-definition printing (split of
//! `format_property` at the construct seam): the
//! `getDefinitionByName` form shared by
//! `ConstructAVM2Item` / `ConstructPropAVM2Item`.

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;

/// Token-tree `getDefinitionByName` construct form when
/// the multiname is a runtime-name multiname with a
/// single namespace (Java `ConstructAVM2Item` /
/// `ConstructPropAVM2Item` `isGetDefinition` branch);
/// `None` when the form does not apply (returns whether
/// the form was printed in the writer version). A missing
/// runtime name item (Java NPE) prints nothing extra.
pub(crate) fn get_definition_by_name_tokens(
    fm: &crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item,
    local_data: &LocalData,
) -> Option<ItemTokens> {
    use ash_abc_core::constant_pool::Multiname;

    if fm.multiname_index <= 0 {
        return None;
    }
    let constants = local_data.constants_avm2.as_deref()?;
    let Some(Multiname::MultinameL { ns_set }) = constants.get_multiname(fm.multiname_index) else {
        return None;
    };
    if constants
        .namespace_set(i32::try_from(*ns_set).unwrap_or(i32::MAX))
        .len()
        != 1
    {
        return None;
    }
    let mut out = genco_lang_as3::Tokens::new();
    out.append("(");
    if local_data.fully_qualified_names.iter().any(|qualified| {
        *qualified
            == crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(
                "flash.utils.getDefinitionByName",
            ))
    }) {
        out.append("flash.utils.getDefinitionByName");
    } else {
        out.append("getDefinitionByName");
    }
    out.append("(");
    if let Some((_, name_index)) = constants.multiname_single_namespace(fm.multiname_index) {
        let nname = if name_index == 0 {
            String::new()
        } else {
            constants
                .namespace_name_by_name_index(name_index)
                .to_raw_string()
        };
        if !nname.is_empty() {
            out.append("\"");
            out.append(
                crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(
                    &nname,
                ),
            );
            out.append("\"+\".\"+");
        }
    }
    if let Some(name) = &fm.name {
        out.append(name.tokens(local_data).into_as3());
    }
    out.append("))");
    Some(ItemTokens::As3(out))
}
