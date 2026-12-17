// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop part of `propagateBreaks` (split of `Graph.java`):
//! outer-loop body last-path walk, universal-to-do-while
//! conversion, and for-to-while demotion when no continue
//! remains.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::{LoopItem, as_loop_item};
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

impl Graph {
    /// Loop-item part of `propagateBreaks` for `list[index]`.
    pub(crate) fn propagate_loop_breaks(
        &mut self,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        index: usize,
    ) {
        let Some((loop_id, loop_ref, has_body)) = as_loop_item(list[index].as_ref()).map(|li| {
            (
                li.loop_ref().borrow().id,
                li.loop_ref().clone(),
                li.has_base_body(),
            )
        }) else {
            return;
        };
        if has_body {
            // Walk the body's last-command path.
            let body = Self::loop_body_take(&mut list[index]);
            if let Some(mut body) = body {
                self.propagate_outer_body_path(&mut body, loop_id);
                Self::loop_body_put_back(&mut list[index], body);
            }
        }
        if list[index].as_any().downcast_ref::<ForItem>().is_none() {
            return;
        }
        let continues = list[index]
            .as_any()
            .downcast_ref::<ForItem>()
            .map_or_else(Vec::new, super::super::block::Block::get_continues);
        if continues.iter().any(|cont| cont.loop_id == loop_id) {
            return;
        }
        let conversion = {
            let Some(fi) = list[index].as_any_mut().downcast_mut::<ForItem>() else {
                return;
            };
            let expression = fi.expression.clone_box();
            let mut commands = fi.commands.take().unwrap_or_default();
            commands.extend(fi.final_commands.take().unwrap_or_default());
            let first = fi.first_commands.take().unwrap_or_default();
            (
                loop_ref.clone(),
                fi.get_src(),
                fi.get_line_start_item(),
                expression,
                commands,
                first,
            )
        };
        let (loop_ref, src, line_start, expression, commands, first) = conversion;
        let wh = WhileItem::new(
            self.dialect.clone(),
            src,
            line_start,
            loop_ref,
            Some(vec![expression]),
            Some(commands),
        );
        list[index] = Box::new(wh);
        for (offset, item) in first.into_iter().enumerate() {
            list.insert(index + offset, item);
        }
    }

    /// Java todos walk over a loop body's last command path
    /// (outer-loop section): inner loops get continues
    /// retargeted and universal loops may become do-while.
    fn propagate_outer_body_path(
        &mut self,
        list: &mut [Box<dyn GraphTargetItem>],
        outer_loop_id: i64,
    ) {
        let Some(last_index) = list.len().checked_sub(1) else {
            return;
        };
        if as_loop_item(list[last_index].as_ref()).is_some() {
            let inner_loop_id =
                as_loop_item(list[last_index].as_ref()).map_or(-1, |li| li.loop_ref().borrow().id);
            Self::change_continue_to_break_block(
                &mut list[last_index],
                outer_loop_id,
                inner_loop_id,
                self,
            );
            if let Some(universal) = list[last_index]
                .as_any_mut()
                .downcast_mut::<UniversalLoopItem>()
            {
                let mut commands = universal.take_commands();
                let converted = Self::universal_to_dowhile(
                    &mut commands,
                    inner_loop_id,
                    universal.get_src(),
                    universal.get_line_start_item(),
                    universal.loop_ref().clone(),
                    self.dialect.clone(),
                );
                match converted {
                    Some(dowhile) => {
                        list[last_index] = Box::new(dowhile);
                    }
                    None => universal.set_commands(commands),
                }
            }
            return;
        }
        if is_block_item(list[last_index].as_ref()) {
            let last_is_switch = list[last_index]
                .as_any()
                .downcast_ref::<SwitchItem>()
                .is_some();
            if let Some(subs) = block_subs_mut(&mut list[last_index]) {
                let sub_count = subs.len();
                for (sub_idx, sub) in subs.into_iter().enumerate() {
                    if last_is_switch && sub_idx + 1 != sub_count {
                        continue;
                    }
                    self.propagate_outer_body_path(sub, outer_loop_id);
                }
            }
        }
    }

    /// Universal-loop to do-while conversion (Java inline
    /// phase): trailing if with single break branch.
    fn universal_to_dowhile(
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        inner_loop_id: i64,
        src: Option<std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
        line_start: Option<std::rc::Rc<dyn crate::graph::graph_source_item::GraphSourceItem>>,
        loop_ref: crate::graph::loop_::LoopRef,
        dialect: Option<std::rc::Rc<dyn crate::graph::graph_target_dialect::GraphTargetDialect>>,
    ) -> Option<DoWhileItem> {
        let last = commands.last()?;
        let ifi = last.as_any().downcast_ref::<IfItem>()?.clone();
        let mut inverted = false;
        let mut found = false;
        if ifi.on_false.is_empty()
            && ifi.on_true.len() == 1
            && ifi.on_true[0]
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == inner_loop_id)
        {
            found = true;
            inverted = true;
        } else if ifi.on_true.is_empty()
            && ifi.on_false.len() == 1
            && ifi.on_false[0]
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some_and(|br| br.loop_id == inner_loop_id)
        {
            found = true;
        }
        if !found {
            return None;
        }
        commands.pop();
        let expression_single = if inverted {
            ifi.expression.clone_box().invert(None)
        } else {
            ifi.expression.clone_box()
        };
        Some(DoWhileItem::new(
            dialect,
            src,
            line_start,
            loop_ref,
            Some(std::mem::take(commands)),
            Some(vec![expression_single]),
        ))
    }
}
