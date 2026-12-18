// SPDX-License-Identifier: LGPL-3.0-or-later
//! Output mechanics of `TranslateStack` (split of
//! `TranslateStack.java`): `push`/`pop`, `popFromOutput`,
//! `moveToStack`, `addToOutput`, `finishBlock`, `allowSwap`.

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::graph::block::item_class;
use crate::graph::graph_target_item::{GraphTargetItem, target_base::ItemClass};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::translate_stack::TranslateStack;

impl TranslateStack {
    /// Java `push(GraphTargetItem)` full semantics.
    pub(crate) fn push_impl(&mut self, mut item: Box<dyn GraphTargetItem>) {
        if !self.output_queue.is_empty() {
            self.finish_block_connected(false);
        }
        if self.connected_output.is_some() {
            let size = self.connected_output.as_ref().map_or(0, Vec::len);
            item.base_mut().output_pos =
                i32::try_from(self.prev_output_size + size).unwrap_or(i32::MAX);
        }
        self.heal_ir_alignment();
        self.ir_items.push(item.base().recorded_ir.clone());
        self.items.push(item);
    }

    /// Java `pop()` full semantics.
    #[allow(clippy::expect_used, reason = "connected output checked above")]
    pub(crate) fn pop_impl(&mut self) -> Option<Box<dyn GraphTargetItem>> {
        self.pop_entry_impl().map(|(item, _ir)| item)
    }

    /// `pop()` with the recorded IR counterpart (S3 dual-carry).
    #[allow(clippy::expect_used, reason = "connected output checked above")]
    pub(crate) fn pop_entry_impl(
        &mut self,
    ) -> Option<(Box<dyn GraphTargetItem>, Option<crate::ir::ExprRef>)> {
        if !self.output_queue.is_empty() {
            let old_queue: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut self.output_queue);
            self.finish_block_connected(false);
            if let Some(connected) = &mut self.connected_output {
                connected.extend(old_queue);
            }
        }

        if self.items.is_empty() && self.connected_output.is_some() {
            let mut connected = self.connected_output.take().expect("checked above");
            self.move_to_stack(&mut connected);
            self.connected_output = Some(connected);
            if !self.items.is_empty() {
                // Java: `return pop();` (recursive).
                return self.pop_entry_impl();
            }
            let mut connected = self.connected_output.take().expect("checked above");
            let value = self.pop_from_output_inner(&mut connected, 0, true);
            self.connected_output = Some(connected);
            if let Some(value) = value {
                return Some((value, None));
            }
        }

        if self.path.is_some() && self.items.is_empty() {
            // Java: oldpop = getPop(); pop = null; log; emptyPopCount++.
            self.pop = None;
            self.empty_pop_count += 1;
            return Some((Box::new(PopItem::fresh_for_stack()), None));
        }
        self.heal_ir_alignment();
        let ir = self.ir_items.pop().flatten();
        let item = self.items.pop()?;
        Some((item, ir))
    }

    /// Java private `popFromOutput(List, int)` (`is_connected`
    /// mirrors Java `output == connectedOutput`).
    pub(crate) fn pop_from_output_inner(
        &mut self,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        start: usize,
        is_connected: bool,
    ) -> Option<Box<dyn GraphTargetItem>> {
        let mut i = output.len();
        while i > start {
            i -= 1;
            let item = &output[i];
            if item_class(item.as_ref()) == ItemClass::Block {
                return None;
            }
            let Some(push) = item.as_any().downcast_ref::<PushItem>() else {
                continue;
            };
            let Some(value) = push.value().map(GraphTargetItem::clone_box) else {
                continue;
            };
            if let Some(set_temp) = value.as_any().downcast_ref::<SetTemporaryItem>() {
                let temp_index = set_temp.get_temp_index();
                output[i] = value.clone_box();
                return Some(Box::new(TemporaryItem::new(
                    value.base().dialect.clone(),
                    value.get_src(),
                    value.get_line_start_item(),
                    value,
                    temp_index,
                )));
            }
            if let Some(dup) = value.as_any().downcast_ref::<DuplicateItem>() {
                let temp_index = dup.get_temp_index();
                output.remove(i);
                return Some(Box::new(TemporaryItem::new(
                    value.base().dialect.clone(),
                    value.get_src(),
                    value.get_line_start_item(),
                    value,
                    temp_index,
                )));
            }
            let simple = value.is_simple_value();
            let passthrough = value
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some()
                || value.as_any().downcast_ref::<TemporaryItem>().is_some()
                || simple;
            if passthrough {
                output.remove(i);
                return Some(value);
            }
            // Java allocates a temp via localData.maxTempIndex
            // (NPE when localData is null); Rust without local
            // data returns the value directly (documented guard).
            let Some(local_data) = &self.local_data else {
                output.remove(i);
                return Some(value);
            };
            // The cell may be mutably borrowed by the
            // enclosing translatePart (Java shares the
            // object freely); fall back to the stack-local
            // counter (documented deviation — temp indices
            // may diverge from the ctx counter in that path).
            let temp = if let Ok(borrowed) = local_data.try_borrow() {
                let temp = borrowed.max_temp_index().get_val() + 1;
                borrowed.max_temp_index().set_val(temp);
                self.fallback_temp_index = temp;
                temp
            } else {
                self.fallback_temp_index += 1;
                self.fallback_temp_index
            };
            output[i] = Box::new(SetTemporaryItem::new(
                value.base().dialect.clone(),
                value.get_src(),
                value.get_line_start_item(),
                value.clone_box(),
                temp,
                "push".to_string(),
                1,
            ));
            return Some(Box::new(TemporaryItem::new(
                value.base().dialect.clone(),
                value.get_src(),
                value.get_line_start_item(),
                value,
                temp,
            )));
        }
        if is_connected && let Some((mut preceding, preceding_start)) = self.preceding_output.take()
        {
            let value = self.pop_from_output_inner(&mut preceding, preceding_start, false);
            self.preceding_output = Some((preceding, preceding_start));
            return value;
        }
        None
    }

    /// Java `moveToStack(List)`: pushes the trailing push
    /// segment's values (bottom-to-top) onto the stack.
    pub fn move_to_stack(&mut self, output: &mut Vec<Box<dyn GraphTargetItem>>) {
        if !self.items.is_empty() {
            return;
        }
        let mut start = output.len();
        while start > 0
            && output[start - 1]
                .as_any()
                .downcast_ref::<PushItem>()
                .is_some()
        {
            start -= 1;
        }
        while start < output.len() {
            let push = output.remove(start);
            if let Some(push_item) = push.as_any().downcast_ref::<PushItem>()
                && let Some(value) = push_item.value()
            {
                let value = value.clone_box();
                self.push(value);
            }
        }
    }

    /// Java `addToOutput(GraphTargetItem)`.
    pub fn add_to_output(&mut self, item: Box<dyn GraphTargetItem>) {
        // Java: stack empty, or peek is ExceptionAVM2Item /
        // NewActivationAVM2Item (TranslateStack.java:367-368;
        // peek() only evaluated when the stack is non-empty
        // by short-circuit, mirrored here; peek_ref avoids
        // Java peek()'s fallback-item creation).
        let peek_is_avm2_special = !self.items.is_empty()
            && self.peek_ref().is_some_and(|top| {
                top.as_any().downcast_ref::<ExceptionAvm2Item>().is_some()
                    || top
                        .as_any()
                        .downcast_ref::<NewActivationAvm2Item>()
                        .is_some()
            });
        if self.items.is_empty() || peek_is_avm2_special {
            match &mut self.connected_output {
                Some(connected) => connected.push(item),
                // Java NPEs without a connected output; Rust queues
                // the item instead (documented guard).
                None => self.output_queue.push(item),
            }
            return;
        }
        let is_exit = is_exit_item(item.as_ref());
        self.output_queue.push(item);
        if is_exit {
            self.finish_block_connected(false);
        }
    }

    /// Java `finishBlock(List)` (no-branch form).
    pub fn finish_block(&mut self, output: &mut Vec<Box<dyn GraphTargetItem>>) {
        self.finish_block_make_branch(output, false);
    }

    /// Java `finishBlock(List, boolean)`.
    pub fn finish_block_make_branch(
        &mut self,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        make_branch: bool,
    ) {
        if self.connected_output.is_none() {
            return;
        }
        self.finish_block_impl(output, make_branch);
    }

    /// Internal finish against the owned connected output
    /// (Java `finishBlock(connectedOutput)` call sites).
    pub(crate) fn finish_block_connected(&mut self, make_branch: bool) {
        let Some(mut connected) = self.connected_output.take() else {
            return;
        };
        self.finish_block_impl(&mut connected, make_branch);
        self.connected_output = Some(connected);
    }

    fn finish_block_impl(&mut self, output: &mut Vec<Box<dyn GraphTargetItem>>, make_branch: bool) {
        if self.do_no_push_items_to_output {
            output.extend(std::mem::take(&mut self.output_queue));
            return;
        }

        let mut clen = output.len();
        let mut is_exit = false;

        if let Some(last) = self.output_queue.last()
            && self.discards_stack(last.as_ref())
        {
            is_exit = true;
        }
        if clen > 0
            && output[clen - 1]
                .as_any()
                .downcast_ref::<ScriptEndItem>()
                .is_some()
        {
            clen -= 1;
            is_exit |= !self.preserve_stack_on_script_end;
        }
        if clen > 0 && is_exit_item(output[clen - 1].as_ref()) {
            is_exit = true;
            clen -= 1;
        }
        if clen > 0
            && output[clen - 1]
                .as_any()
                .downcast_ref::<BreakItem>()
                .is_some()
        {
            clen -= 1;
        }
        if clen > 0
            && output[clen - 1]
                .as_any()
                .downcast_ref::<ContinueItem>()
                .is_some()
        {
            clen -= 1;
        }

        // Collect-then-splice: same order, one tail move (FLEX-252).
        let stack_items: Vec<Box<dyn GraphTargetItem>> = std::mem::take(&mut self.items);
        let mut retained: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        let mut wrapped: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for item in stack_items {
            if make_branch && is_branch_stack_resistant(item.as_ref()) {
                retained.push(item);
                continue;
            }
            if item.as_any().downcast_ref::<PopItem>().is_none() {
                wrapped.push(if is_exit {
                    item
                } else {
                    Box::new(PushItem::new(item))
                });
            }
        }
        self.items = retained;
        self.ir_items = vec![None; self.items.len()];
        let tail = output.split_off(clen);
        output.extend(wrapped);
        output.extend(tail);

        output.extend(std::mem::take(&mut self.output_queue));
    }

    fn discards_stack(&self, item: &dyn GraphTargetItem) -> bool {
        is_exit_item(item)
            && !(self.preserve_stack_on_script_end
                && item.as_any().downcast_ref::<ScriptEndItem>().is_some())
    }

    /// Java `allowSwap(List)` (active path only).
    pub fn allow_swap(&mut self, output: &mut Vec<Box<dyn GraphTargetItem>>) {
        if !self.items.is_empty() {
            return;
        }
        if output.len() < 3 {
            return;
        }
        let len = output.len();
        let Some(last_push) = output[len - 1].as_any().downcast_ref::<PushItem>() else {
            return;
        };
        let Some(last_value) = last_push.value() else {
            return;
        };
        let Some(temp_item) = last_value.as_any().downcast_ref::<TemporaryItem>() else {
            return;
        };
        let temp_value = temp_item
            .value()
            .map(super::super::graph_target_item::GraphTargetItem::clone_box);
        let Some(set_temp) = output[len - 3].as_any().downcast_ref::<SetTemporaryItem>() else {
            return;
        };
        if set_temp.suffix() != "swap" {
            return;
        }
        if set_temp.get_temp_index() != temp_item.get_temp_index() {
            return;
        }
        let Some(second_push) = output[len - 2].as_any().downcast_ref::<PushItem>() else {
            return;
        };
        let second_value = second_push
            .value()
            .map(super::super::graph_target_item::GraphTargetItem::clone_box);
        output.truncate(len - 3);
        if let Some(second) = second_value {
            self.push(second);
        }
        if let Some(temp) = temp_value {
            self.push(temp);
        }
    }
}

fn is_branch_stack_resistant(item: &dyn GraphTargetItem) -> bool {
    // Java: `p instanceof BranchStackResistant`. No ported item
    // implements the marker yet (AS1/2 for..in items land with the
    // action slice); register concrete types here as they land.
    let _ = item;
    false
}
