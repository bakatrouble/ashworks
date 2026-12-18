// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filtered-check path split of `AVM2Graph.checkLoop`
//! (`for each` over XML-like collections).

use crate::ir::node::Node;
use std::collections::HashSet;

use crate::flash::abc::avm2::model::clauses::filter_avm2_item::FilterAvm2Item;
use crate::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::with_avm2_item::WithAvm2Item;
use crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::while_item::WhileItem;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::check_loop::collect_next_value_regs;

impl Avm2Graph {
    /// Filtered-check handling (Java `checkLoop`
    /// `FilteredCheckAVM2Item` branch). Returns
    /// `None` when handled (Java null), otherwise the
    /// unchanged loop item.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java filtered-check branch over the shared checkLoop locals"
    )]
    pub(super) fn filtered_check_path(
        &self,
        graph: &Graph,
        output: &CmdList,
        stack: &mut TranslateStack,
        w: &mut WhileItem,
        hn: &HasNextAvm2Item,
        hn_obj: &dyn GraphTargetItem,
        filtered_check: &FilteredCheckAvm2Item,
        local_data: &Avm2LocalData,
        loop_item: &dyn LoopItem,
    ) -> Option<Box<dyn GraphTargetItem>> {
        let _ = hn;
        let _ = hn_obj;
        // All items are moved from stack to output before
        // entering while; this code block moves them back
        // to stack.
        let mut pushnum = 0usize;
        {
            let borrowed = output.borrow();
            let len = borrowed.len();
            let mut i = len.saturating_sub(2);
            loop {
                let is_push = borrowed
                    .items()
                    .get(i)
                    .is_some_and(|item| item.as_any().downcast_ref::<PushItem>().is_some());
                if is_push {
                    pushnum += 1;
                } else {
                    break;
                }
                if i == 0 {
                    break;
                }
                i -= 1;
            }
        }
        {
            let rem = output
                .borrow()
                .len()
                .saturating_sub(1)
                .saturating_sub(pushnum);
            for _ in 0..pushnum {
                let removed = output.borrow_mut().remove_at(rem);
                if let Some(value) = removed
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|push| push.value())
                {
                    stack.push(value.clone_box());
                }
            }
        }

        let Some(commands) = w.commands.as_mut() else {
            return Some(loop_item.clone_box());
        };
        if commands.len() < 3 {
            return Some(loop_item.clone_box());
        }
        let mut pos = 0usize;
        let mut local_regs_to_kill: HashSet<i32> = HashSet::new();
        while commands
            .get(pos)
            .is_some_and(|item| item.as_any().downcast_ref::<SetLocalAvm2Item>().is_some())
        {
            if let Some(set_local) = commands[pos].as_any().downcast_ref::<SetLocalAvm2Item>()
                && let Some(value) = set_local.get_value()
            {
                collect_next_value_regs(value, &mut local_regs_to_kill);
            }
            pos += 1;
        }
        let Some(ft) = commands.get(pos).map(|item| item.clone_box()) else {
            return Some(loop_item.clone_box());
        };
        let Some(with_item) = ft.as_any().downcast_ref::<WithAvm2Item>() else {
            return Some(loop_item.clone_box());
        };
        if let Some(scope_set_local) = with_item.scope.as_any().downcast_ref::<SetLocalAvm2Item>()
            && let Some(scope_value) = scope_set_local.get_value()
        {
            collect_next_value_regs(scope_value, &mut local_regs_to_kill);
        }
        pos += 1;
        let mut with_commands: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        while pos < commands.len()
            && commands[pos]
                .as_any()
                .downcast_ref::<WithEndAvm2Item>()
                .is_none()
        {
            with_commands.push(commands[pos].clone_box());
            pos += 1;
        }

        let mut expr: Box<dyn GraphTargetItem>;
        let mut get_local_object_ip: i32 = -1;
        let mut reg_index: i32 = -1;
        let line_start = local_data.line_start_instruction_typed();
        if with_commands.last().is_some() {
            if let Some(if_item) = with_commands
                .last()
                .and_then(|item| item.as_any().downcast_ref::<IfItem>())
            {
                if if_item.on_true.first().is_some_and(|item| {
                    item.as_any()
                        .downcast_ref::<SetPropertyAvm2Item>()
                        .is_some()
                }) {
                    let first_true = if_item.on_true[0].clone_box();
                    if let Some(set_prop) =
                        first_true.as_any().downcast_ref::<SetPropertyAvm2Item>()
                        && let Some(object_local) =
                            set_prop.object.as_any().downcast_ref::<LocalRegAvm2Item>()
                    {
                        let address = match object_local.base().src.as_ref() {
                            Some(src) => src.get_address(),
                            None => 0,
                        };
                        get_local_object_ip = self.code.borrow().adr2pos(address).unwrap_or(-1);
                        reg_index = object_local.reg_index;
                    }
                }
                expr = if_item.expression.get_not_coerced();
                if with_commands.len() > 1 {
                    with_commands.pop();
                    with_commands.push(expr);
                    expr = Box::new(CommaExpressionItem::new(
                        graph.dialect.clone(),
                        None,
                        line_start.clone().map(|ins| {
                            ins as std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>
                        }),
                        std::mem::take(&mut with_commands),
                    ));
                }
            } else {
                // There is no if - this means there was
                // something that can be evaluated on
                // compiletime and compiler removed the
                // whole if (ASC2 does this).
                with_commands.push(Box::new(FalseItem::new(
                    graph.dialect.clone(),
                    None,
                    line_start.clone().map(|ins| {
                        ins as std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>
                    }),
                )));
                expr = Box::new(CommaExpressionItem::new(
                    graph.dialect.clone(),
                    None,
                    line_start.clone().map(|ins| {
                        ins as std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>
                    }),
                    std::mem::take(&mut with_commands),
                ));
            }
        } else {
            expr = Box::new(FalseItem::new(
                graph.dialect.clone(),
                None,
                line_start.clone().map(|ins| {
                    ins as std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>
                }),
            ));
        }
        let filter = FilterAvm2Item::new(None, None, filtered_check.object.clone_box(), expr);

        if reg_index == -1 {
            reg_index =
                super::check_filtered_helpers::search_xml_list_reg(output, &self.abc, local_data);
        }

        local_regs_to_kill.insert(reg_index);
        if let Some(obj_local) = hn_obj.as_any().downcast_ref::<LocalRegAvm2Item>() {
            local_regs_to_kill.insert(obj_local.reg_index);
        }

        let set_local_ip =
            super::check_filtered_helpers::search_set_local_ip(output, reg_index, &self.code);
        let mut usages: crate::graph::fast_hasher::FastHashSet<i32> =
            crate::graph::fast_hasher::fast_hash_set();
        if set_local_ip > -1 {
            usages = local_data.get_set_local_usages(set_local_ip);
            usages.remove(&get_local_object_ip);
        }

        {
            let len = output.borrow().len();
            let mut i = len.saturating_sub(2);
            loop {
                if local_regs_to_kill.is_empty() {
                    break;
                }
                let item = output.borrow().items().get(i).map(|item| item.clone_box());
                let Some(item) = item else {
                    break;
                };
                if let Some(set_local) = item.as_any().downcast_ref::<SetLocalAvm2Item>() {
                    let reg = set_local.reg_index;
                    if local_regs_to_kill.contains(&reg) {
                        output.borrow_mut().remove_at(i);
                    }
                    // Java also assigns `setLocal.value = filter` when
                    // reg == regIndex, but regIndex is always in the
                    // kill set above, so the item was just removed
                    // and the assignment is unobservable (documented).
                } else if item.as_any().downcast_ref::<PushItem>().is_some() {
                    // ignored
                } else {
                    break;
                }
                if i == 0 {
                    break;
                }
                i -= 1;
            }
        }

        let mut first_push_pos: i32 = -1;
        {
            let len = output.borrow().len();
            let mut idx = len.saturating_sub(2);
            loop {
                let is_push = output
                    .borrow()
                    .items()
                    .get(idx)
                    .is_some_and(|item| item.as_any().downcast_ref::<PushItem>().is_some());
                if is_push {
                    first_push_pos = i32::try_from(idx).unwrap_or(-1);
                } else {
                    break;
                }
                if idx == 0 {
                    break;
                }
                idx -= 1;
            }
        }
        if first_push_pos > -1 {
            let max = i32::try_from(output.borrow().len()).unwrap_or(0) - 2;
            let mut i = first_push_pos;
            while i <= max {
                let removed = output
                    .borrow_mut()
                    .remove_at(usize::try_from(first_push_pos).unwrap_or(0));
                if let Some(value) = removed
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(|push| push.value())
                {
                    stack.push(value.clone_box());
                }
                i += 1;
            }
        }
        if usages.is_empty() {
            output.borrow_mut().add(Node::from_legacy(Box::new(filter)));
        } else {
            local_data
                .local_regs
                .borrow_mut()
                .insert(reg_index, Box::new(filter));
        }
        None
    }
}
