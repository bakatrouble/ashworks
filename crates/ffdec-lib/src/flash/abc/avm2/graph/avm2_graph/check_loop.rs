// SPDX-License-Identifier: LGPL-3.0-or-later
//! `checkLoop` split of `AVM2Graph`: filtered-check
//! (`for each` over XML-like collections with
//! `FilteredCheckAVM2Item`) detection. Enumeration
//! recognition lives in `check_enumeration`.

use std::collections::HashSet;

use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;

pub(super) fn collect_next_value_regs(value: &dyn GraphTargetItem, kills: &mut HashSet<i32>) {
    let Some(next_value) = value.as_any().downcast_ref::<NextValueAvm2Item>() else {
        return;
    };
    if let Some(local) = next_value.index.as_any().downcast_ref::<LocalRegAvm2Item>() {
        kills.insert(local.reg_index);
    }
    if let Some(local) = next_value.obj.as_any().downcast_ref::<LocalRegAvm2Item>() {
        kills.insert(local.reg_index);
    }
}

impl Avm2Graph {
    /// Java `checkLoop`.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java AVM2Graph.checkLoop filtered-check body"
    )]
    pub(super) fn check_loop_impl(
        &self,
        graph: &Graph,
        output: &CmdList,
        loop_item: &dyn LoopItem,
        local_data: &Avm2LocalData,
        stack: &mut TranslateStack,
    ) -> Option<Box<dyn GraphTargetItem>> {
        if graph.do_not_process_ifs {
            return Some(loop_item.clone_box());
        }
        let Some(w) = loop_item.as_any().downcast_ref::<WhileItem>() else {
            return Some(loop_item.clone_box());
        };
        let mut w = w.clone();
        let expression: Vec<Box<dyn GraphTargetItem>> =
            w.expression.as_deref().map_or_else(Vec::new, |items| {
                items.iter().map(|item| item.clone_box()).collect()
            });
        let hn = expression
            .last()
            .and_then(|item| item.as_any().downcast_ref::<HasNextAvm2Item>().cloned());
        let Some(hn) = hn else {
            return Some(loop_item.clone_box());
        };
        let Some(hn_obj) = hn.obj.as_ref().map(|obj| obj.clone_box()) else {
            return Some(loop_item.clone_box());
        };
        let through_filtered = hn_obj
            .get_not_coerced()
            .get_through_register()
            .get_not_coerced();
        let filtered_check = through_filtered
            .as_any()
            .downcast_ref::<FilteredCheckAvm2Item>()
            .cloned();
        let Some(filtered_check) = filtered_check else {
            let mut w = w;
            let mut loop_index = i32::try_from(output.borrow().len()).unwrap_or(0) - 1;
            return Some(self.check_enumeration_loop(
                &super::check_enumeration::MarkedOutput(output),
                &mut loop_index,
                &mut w,
                &hn,
                &|ip| local_data.get_set_local_usages(ip),
            ));
        };
        self.filtered_check_path(
            graph,
            output,
            stack,
            &mut w,
            &hn,
            hn_obj.as_ref(),
            &filtered_check,
            local_data,
            loop_item,
        )
    }
}
