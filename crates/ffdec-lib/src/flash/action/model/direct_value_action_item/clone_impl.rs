// SPDX-License-Identifier: LGPL-3.0-or-later
//! `arena_copy` for `DirectValueActionItem` (split of
//! `mod.rs` for the layout limit).

use crate::graph::model::local_data::LocalData;

use super::DirectValueActionItem;

impl DirectValueActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
            constants: self.constants.clone(),
            computed_reg_value: self.computed_reg_value,
        }
    }
}

/// Printed register name (Java
/// `IdentifiersDeobfuscation.printIdentifier(swf,
/// used, false, register.translate())`,
/// DirectValueActionItem.java:149-151/:175/:208;
/// SWF None + cloned used set — see
/// FindDefAVM2Item doc, 6e-97).
pub(super) fn printed_register(
    register: &crate::flash::action::swf4::push::RegisterNumber,
    local_data: &LocalData,
) -> String {
    let mut used = local_data.used_deobfuscations.clone();
    crate::flash::identifiers_deobfuscation::print::print_identifier(
        None,
        &mut used,
        false,
        &register.translate(),
        &[],
    )
}
