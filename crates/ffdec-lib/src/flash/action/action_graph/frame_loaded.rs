// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame-loaded flag-name state capture for the
//! IR boundary (FLEX-282 AS2 seam): the reserved
//! name set behind `allocateFrameLoadedFlag`.
//! The branch resolution itself lives in
//! `ir::final_process_as2_frame`.

use crate::graph::graph_target_item::GraphTargetItem;

use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::ActionGraph;

/// Collects direct-value string constants under an
/// item (Java allocateFrameLoadedFlag visitor, which
/// checks each item and recurses into its subs).
pub(super) fn collect_direct_strings(
    item: &dyn GraphTargetItem,
    reserved: &mut std::collections::HashSet<String>,
) {
    if let Some(dv) = item.as_any().downcast_ref::<DirectValueActionItem>()
        && dv.is_string()
        && let Some(text) = dv.get_as_string()
    {
        reserved.insert(text);
    }
    for sub in item.get_all_sub_items() {
        collect_direct_strings(sub.as_ref(), reserved);
    }
}

impl ActionGraph {
    /// Copies the AS2 final-process state (max temp
    /// index, frame-loaded reserved names, register
    /// reads) into captured final-process data for the
    /// IR boundary (FLEX-282 AS2 seam).
    pub fn capture_final_extras(
        &self,
        data: &mut crate::flash::final_process_local_data::FinalProcessLocalData,
    ) {
        data.as2_max_temp_index = *self.max_temp_index.borrow();
        if let Some(scope) = self.frame_loaded_scope.borrow().as_ref() {
            let mut reserved = std::collections::HashSet::new();
            for item in scope {
                collect_direct_strings(item.as_ref(), &mut reserved);
            }
            data.as2_frame_loaded_reserved_names = reserved;
        }
        if let Some(usage) = self.get_register_usage() {
            data.as2_register_reads = usage.reads_by_address();
        }
        data.as2_shared_operand_stack = *self.shares_operand_stack.borrow();
        data.as2_reg_names
            .clone_from(&self.source.register_names.borrow());
    }
}
