// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class-item printable-name helper (Java
//! `ClassAVM2Item.appendTo` name form), used by the IR
//! converter's class-item display capture.

use crate::graph::model::local_data::LocalData;

/// Text for a `ClassAvm2Item` (Java `appendTo`).
/// Text for a `ClassAvm2Item` (Java `appendTo`).
#[must_use]
pub fn class_item_text(
    item: &crate::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item,
    local_data: &LocalData,
) -> Option<String> {
    if let Some(chain) = &item.class_name_as_str {
        // Java ClassAVM2Item.appendTo
        // (ClassAVM2Item.java:70): fully-qualified →
        // printable chain, else printable last segment.
        if local_data.fully_qualified_names.contains(chain) {
            let mut used = local_data.used_deobfuscations.clone();
            return Some(chain.to_printable_string(&mut used, None, true));
        }
        let mut used = local_data.used_deobfuscations.clone();
        return Some(
            crate::flash::identifiers_deobfuscation::print::print_identifier(
                None,
                &mut used,
                true,
                chain.get_last(),
                &[],
            ),
        );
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
