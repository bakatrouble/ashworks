// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Graph.finalProcess` entry: enumeration
//! re-check, switch merge, level-0 trims and
//! self-assign removal, then the HasNext-if /
//! cleanup / bottom-setlocals segments, ending with
//! the base `finalProcess` (Java `super` call). The
//! large commented-out swap-assignment block in
//! Java (lines 3483-3612) is dead code upstream and
//! is not ported.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::while_item::WhileItem;

use super::Avm2Graph;
use super::check_enumeration::PlainOutput;

impl Avm2Graph {
    /// Java `finalProcess` (AVM2 override).
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java finalProcess orchestration over its segment helpers"
    )]
    pub(super) fn final_process_impl(
        &self,
        graph: &mut Graph,
        parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        level: i32,
        local_data: &mut FinalProcessLocalData,
        path: Option<&str>,
    ) {
        if graph.do_not_process_ifs {
            return;
        }

        // Enumeration re-check (switch-break propagation
        // can expose an enumeration condition only after
        // checkLoop saw the while).
        let mut i = 0usize;
        while i < list.len() {
            let Some(w_snapshot) = list[i].as_any().downcast_ref::<WhileItem>().cloned() else {
                i += 1;
                continue;
            };
            let hn = w_snapshot
                .expression
                .as_deref()
                .filter(|expr| expr.len() == 1)
                .and_then(|expr| expr[0].as_any().downcast_ref::<HasNextAvm2Item>())
                .cloned();
            let Some(hn) = hn else {
                i += 1;
                continue;
            };
            let Some(hn_obj) = hn.obj.as_ref().map(|obj| obj.clone_box()) else {
                i += 1;
                continue;
            };
            let through_filtered = hn_obj
                .get_not_coerced()
                .get_through_register()
                .get_not_coerced();
            if through_filtered
                .as_any()
                .downcast_ref::<FilteredCheckAvm2Item>()
                .is_some()
            {
                i += 1;
                continue;
            }
            let cell = RefCell::new(std::mem::take(list));
            let mut loop_index = i32::try_from(i).unwrap_or(0);
            let mut w_owned = w_snapshot;
            let replacement = self.check_enumeration_loop(
                &PlainOutput(&cell),
                &mut loop_index,
                &mut w_owned,
                &hn,
                &|ip| local_data.get_register_usage(ip),
            );
            *list = cell.into_inner();
            let new_index = usize::try_from(loop_index).unwrap_or(i);
            if new_index < list.len() {
                list[new_index] = replacement;
                i = new_index;
            }
            i += 1;
        }

        self.final_process_merge_switches(graph, list);

        if level == 0
            && list
                .last()
                .is_some_and(|item| item.as_any().downcast_ref::<ReturnVoidAvm2Item>().is_some())
        {
            list.pop();
        }

        if level == 0 {
            self.final_process_self_assignments(list, local_data);
        }

        self.final_process_has_next_ifs(list);
        self.final_process_cleanup(list, local_data);
        self.final_process_bottom_setlocals(parent, list, local_data);

        graph.base_final_process(parent, list, level, local_data, path);
    }

    /// Java `finalProcess` level-0 segment: removes
    /// self-assignments through findproperty and
    /// activation slots (Java recomputes
    /// `body.getLocalRegNames(abc)`; the port uses the
    /// map carried by the final-process data, filled
    /// by `getFinalData` — documented approximation).
    fn final_process_self_assignments(
        &self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        local_data: &FinalProcessLocalData,
    ) {
        let local_reg_names = &local_data.avm2_local_reg_names;
        let mut i = 0usize;
        while i < list.len() {
            let mut remove_current = false;
            if let Some(set_prop) = list[i].as_any().downcast_ref::<SetPropertyAvm2Item>() {
                let object_is_find = set_prop
                    .object
                    .as_any()
                    .downcast_ref::<FindPropertyAvm2Item>()
                    .is_some();
                let prop_name = set_prop
                    .property_name
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                    .cloned();
                let value_reg = set_prop
                    .base()
                    .value
                    .as_deref()
                    .and_then(|value| value.as_any().downcast_ref::<LocalRegAvm2Item>())
                    .map(|local| local.reg_index);
                if object_is_find
                    && let Some(prop_name) = prop_name
                    && let Some(reg_index) = value_reg
                    && prop_name.resolved_multiname_name.as_deref()
                        == Some(
                            local_reg_name(local_reg_names, reg_index, &HashSet::new()).as_str(),
                        )
                {
                    remove_current = true;
                }
            }
            if !remove_current
                && let Some(set_slot) = list[i].as_any().downcast_ref::<SetSlotAvm2Item>()
                && set_slot
                    .slot_object
                    .as_any()
                    .downcast_ref::<NewActivationAvm2Item>()
                    .is_some()
                && let Some(slot_name_index) = set_slot.slot_name_index
            {
                let slot_value_reg = set_slot
                    .base()
                    .value
                    .as_deref()
                    .map(crate::graph::graph_target_item::target_base::not_coerced_no_dup_ref)
                    .and_then(|value| {
                        value
                            .as_any()
                            .downcast_ref::<LocalRegAvm2Item>()
                            .map(|local| local.reg_index)
                    });
                if let Some(slot_reg) = slot_value_reg {
                    let constants = Avm2ConstantPool::new(self.abc.clone());
                    let slot_name = constants.multiname_get_name(
                        slot_name_index,
                        &HashSet::new(),
                        &[],
                        true,
                        true,
                    );
                    if local_reg_names.values().any(|name| name == &slot_name) {
                        for (reg_index, name) in local_reg_names {
                            if name == &slot_name && slot_reg == *reg_index {
                                remove_current = true;
                                break;
                            }
                        }
                    }
                }
            }
            if remove_current {
                list.remove(i);
                continue;
            }
            i += 1;
        }
    }
}
