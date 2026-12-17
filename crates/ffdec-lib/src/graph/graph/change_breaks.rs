// SPDX-License-Identifier: LGPL-3.0-or-later
//! Break/continue retargeting helpers of `Graph` (split of
//! `Graph.java`): `changeContinueToBreak`,
//! `changeBreakToBreak`, loop-body access, and break
//! renaming over a whole item tree.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::for_item::ForItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::switch_item::SwitchItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::model::while_item::WhileItem;

/// Mutable base-body command list of a loop item (Java
/// `getBaseBodyCommands()` live list); `UniversalLoopItem`
/// is handled via take/set by callers.
pub(crate) fn loop_body_mut(
    item: &mut Box<dyn GraphTargetItem>,
) -> Option<&mut Vec<Box<dyn GraphTargetItem>>> {
    use std::any::TypeId;

    let type_id = item.as_any().type_id();
    if type_id == TypeId::of::<WhileItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<WhileItem>()
            .and_then(|whi| whi.commands.as_mut());
    }
    if type_id == TypeId::of::<DoWhileItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<DoWhileItem>()
            .and_then(|dowhile| dowhile.commands.as_mut());
    }
    if type_id == TypeId::of::<ForItem>() {
        return item
            .as_any_mut()
            .downcast_mut::<ForItem>()
            .and_then(|fori| fori.commands.as_mut());
    }
    None
}

/// Renames breaks targeting `from` to `to` in the whole item
/// tree (Java `getBreaks()` live mutation).
pub(crate) fn rename_breaks_tree(item: &mut Box<dyn GraphTargetItem>, from: i64, to: i64) {
    if let Some(br) = item.as_any_mut().downcast_mut::<BreakItem>() {
        if br.loop_id == from {
            br.loop_id = to;
        }
        return;
    }
    if let Some(ifi) = item.as_any_mut().downcast_mut::<IfItem>() {
        rename_breaks_tree(&mut ifi.expression, from, to);
        for child in &mut ifi.on_true {
            rename_breaks_tree(child, from, to);
        }
        for child in &mut ifi.on_false {
            rename_breaks_tree(child, from, to);
        }
        return;
    }
    if let Some(subs) = block_subs_mut(item) {
        for sub in subs {
            for child in sub {
                rename_breaks_tree(child, from, to);
            }
        }
    }
}

impl Graph {
    /// Takes a loop item's base body (Java live list).
    pub(crate) fn loop_body_take(
        item: &mut Box<dyn GraphTargetItem>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        if let Some(whi) = item.as_any_mut().downcast_mut::<WhileItem>() {
            return whi.commands.take();
        }
        if let Some(universal) = item.as_any_mut().downcast_mut::<UniversalLoopItem>() {
            return Some(universal.take_commands());
        }
        if let Some(dowhile) = item.as_any_mut().downcast_mut::<DoWhileItem>() {
            return dowhile.commands.take();
        }
        if let Some(fori) = item.as_any_mut().downcast_mut::<ForItem>() {
            return fori.commands.take();
        }
        None
    }

    /// Puts a loop item's base body back.
    pub(crate) fn loop_body_put_back(
        item: &mut Box<dyn GraphTargetItem>,
        body: Vec<Box<dyn GraphTargetItem>>,
    ) {
        if let Some(whi) = item.as_any_mut().downcast_mut::<WhileItem>() {
            whi.commands = Some(body);
            return;
        }
        if let Some(universal) = item.as_any_mut().downcast_mut::<UniversalLoopItem>() {
            universal.set_commands(body);
            return;
        }
        if let Some(dowhile) = item.as_any_mut().downcast_mut::<DoWhileItem>() {
            dowhile.commands = Some(body);
            return;
        }
        if let Some(fori) = item.as_any_mut().downcast_mut::<ForItem>() {
            fori.commands = Some(body);
        }
    }

    /// Changes continues to breaks in a block (Java
    /// `changeContinueToBreak(Block, ...)`).
    pub fn change_continue_to_break_block(
        blk: &mut Box<dyn GraphTargetItem>,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        if let Some(subs) = block_subs_mut(blk) {
            for sub in subs {
                Self::change_continue_to_break(sub, continue_loop_id, break_loop_id, graph);
            }
        }
        if let Some(switch_item) = blk.as_any_mut().downcast_mut::<SwitchItem>() {
            graph.fix_switch_end(switch_item);
        }
    }

    /// Changes continues to breaks in a list (Java
    /// `changeContinueToBreak(List, ...)`).
    #[allow(clippy::needless_range_loop, reason = "index replacement mirrors Java")]
    pub fn change_continue_to_break(
        items: &mut [Box<dyn GraphTargetItem>],
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        for idx in 0..items.len() {
            if is_block_item(items[idx].as_ref()) {
                Self::change_continue_to_break_block(
                    &mut items[idx],
                    continue_loop_id,
                    break_loop_id,
                    graph,
                );
            }
            let replacement = {
                let item = &items[idx];
                item.as_any()
                    .downcast_ref::<ContinueItem>()
                    .filter(|cont| cont.loop_id == continue_loop_id)
                    .map(|cont| {
                        Box::new(BreakItem::new(
                            graph.dialect.clone(),
                            cont.get_src(),
                            cont.get_line_start_item(),
                            break_loop_id,
                        )) as Box<dyn GraphTargetItem>
                    })
            };
            if let Some(replacement) = replacement {
                items[idx] = replacement;
            }
        }
    }

    /// Changes break targets in a list (Java
    /// `changeBreakToBreak`).
    #[allow(clippy::needless_range_loop, reason = "index walk mirrors Java")]
    pub fn change_break_to_break(
        items: &mut [Box<dyn GraphTargetItem>],
        break_loop_id_from: i64,
        break_loop_id_to: i64,
    ) {
        for idx in 0..items.len() {
            if is_block_item(items[idx].as_ref())
                && let Some(subs) = block_subs_mut(&mut items[idx])
            {
                for sub in subs {
                    Self::change_break_to_break(sub, break_loop_id_from, break_loop_id_to);
                }
            }
            if let Some(br) = items[idx].as_any_mut().downcast_mut::<BreakItem>()
                && br.loop_id == break_loop_id_from
            {
                br.loop_id = break_loop_id_to;
            }
        }
    }
}
