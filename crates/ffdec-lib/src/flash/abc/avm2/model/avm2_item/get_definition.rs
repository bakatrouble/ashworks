// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct-definition printing (split of
//! `format_property` at the construct seam): the
//! `getDefinitionByName` form shared by
//! `ConstructAVM2Item` / `ConstructPropAVM2Item`.

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::model::local_data::LocalData;

/// Appends the `getDefinitionByName` construct form
/// when the multiname is a runtime-name multiname with
/// a single namespace (Java `ConstructAVM2Item` /
/// `ConstructPropAVM2Item` `isGetDefinition` branch);
/// returns whether the form was printed. A missing
/// runtime name item (Java NPE) prints nothing extra.
pub(crate) fn append_get_definition_by_name(
    writer: &mut GraphTextWriter,
    fm: &crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item,
    local_data: &LocalData,
) -> bool {
    use ash_abc_core::constant_pool::Multiname;

    if fm.multiname_index <= 0 {
        return false;
    }
    let Some(constants) = &local_data.constants_avm2 else {
        return false;
    };
    let Some(Multiname::MultinameL { ns_set }) = constants.get_multiname(fm.multiname_index) else {
        return false;
    };
    if constants
        .namespace_set(i32::try_from(*ns_set).unwrap_or(i32::MAX))
        .len()
        != 1
    {
        return false;
    }
    writer.append("(");
    if local_data.fully_qualified_names.iter().any(|qualified| {
        *qualified
            == crate::graph::dotted_chain::DottedChain::parse_no_suffix(Some(
                "flash.utils.getDefinitionByName",
            ))
    }) {
        writer.append("flash.utils.getDefinitionByName");
    } else {
        writer.append("getDefinitionByName");
    }
    writer.append("(");
    if let Some((_, name_index)) = constants.multiname_single_namespace(fm.multiname_index) {
        let nname = if name_index == 0 {
            String::new()
        } else {
            constants
                .namespace_name_by_name_index(name_index)
                .to_raw_string()
        };
        if !nname.is_empty() {
            writer.append("\"");
            writer.append(
                &crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string(
                    &nname,
                ),
            );
            writer.append("\"+\".\"+");
        }
    }
    if let Some(name) = &fm.name {
        name.append_to(writer, local_data);
    }
    writer.append("))");
    true
}
