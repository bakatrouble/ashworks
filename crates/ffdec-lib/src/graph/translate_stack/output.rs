// SPDX-License-Identifier: LGPL-3.0-or-later
//! Output mechanics of `TranslateStack` (split of
//! `TranslateStack.java`): `push`/`pop`, `popFromOutput`,
//! `moveToStack`, `addToOutput`, `finishBlock`, `allowSwap`.

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::node::Node;

impl TranslateStack {
    /// Java `push(GraphTargetItem)` full semantics.
    pub(crate) fn push_impl(&mut self, mut item: Box<dyn GraphTargetItem>) {
        if !self.output_queue.is_empty() {
            self.finish_block_connected(false);
        }
        if self.connected_output.is_some() && !item.is_shared_carrier() {
            let size = self.connected_output.as_ref().map_or(0, Vec::len);
            item.base_mut().output_pos =
                i32::try_from(self.prev_output_size + size).unwrap_or(i32::MAX);
        }
        self.heal_ir_alignment();
        self.ir_items.push(item.base().recorded_ir.clone());
        let id = self.arena.borrow_mut().alloc(item);
        self.items.push(id);
    }

    /// Java `pop()` full semantics.
    pub(crate) fn pop_impl(&mut self) -> Option<Box<dyn GraphTargetItem>> {
        self.pop_entry_impl().map(|(item, _ir)| item)
    }

    /// `pop()` with the recorded IR counterpart (S3 dual-carry).
    #[expect(clippy::expect_used, reason = "connected output checked above")]
    pub(crate) fn pop_entry_impl(
        &mut self,
    ) -> Option<(Box<dyn GraphTargetItem>, Option<crate::ir::ExprRef>)> {
        if !self.output_queue.is_empty() {
            let old_queue: Vec<Node> = std::mem::take(&mut self.output_queue);
            self.finish_block_connected(false);
            if let Some(connected) = &mut self.connected_output {
                connected.extend(old_queue);
            }
        }

        if self.items.is_empty() && self.connected_output.is_some() {
            let mut connected = self.connected_output.take().expect("checked above");
            self.move_nodes_to_stack(&mut connected);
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

        // Flip seam: Java `pop()` recovers from the one
        // aliased connected output list, which holds push
        // items drained by earlier parts' `finishBlock`
        // calls. In the flip those drained values live as
        // `Stmt::Push` in the checked-out statement list;
        // move its trailing push segment back (Java
        // `moveToStack`) before underflowing to a pop item.
        if self.items.is_empty() && self.connected_stmt_output.is_some() {
            let mut stmts = self.connected_stmt_output.take().expect("checked above");
            self.move_push_stmts_to_stack(&mut stmts);
            self.connected_stmt_output = Some(stmts);
            if !self.items.is_empty() {
                let ir = self.ir_items.pop().flatten();
                let id = self.items.pop()?;
                let item = self.arena.borrow().take_or_clone(id);
                return Some((item, ir));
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
        let id = self.items.pop()?;
        let item = self.arena.borrow().take_or_clone(id);
        Some((item, ir))
    }

    /// Java `moveToStack(List)`: pushes the trailing push
    /// segment's values (bottom-to-top) onto the stack.
    pub fn move_to_stack(&mut self, output: &mut Vec<Box<dyn GraphTargetItem>>) {
        if !self.items.is_empty() {
            return;
        }
        let mut start = output.len();
        while start > 0
            && (output[start - 1].is_shared_carrier()
                || output[start - 1]
                    .as_any()
                    .downcast_ref::<PushItem>()
                    .is_some())
        {
            start -= 1;
        }
        // The segment is the output tail: drain it in one
        // pass (per-element `remove(start)` shifts are
        // quadratic on long straight-line parts).
        let segment: Vec<Box<dyn GraphTargetItem>> = output.drain(start..).collect();
        for push in segment {
            if push.is_shared_carrier() {
                // Already a bare value (finish_block put
                // it back unwrapped); push it as-is.
                self.push(push);
            } else if let Some(push_item) = push.as_any().downcast_ref::<PushItem>()
                && let Some(value_rc) = push_item.base().value.clone()
            {
                // Java pushes the value reference itself
                // (`TranslateStack.moveToStack`); share the
                // `Rc` instead of deep-cloning the tree.
                self.push(Box::new(crate::graph::model::shared_item::SharedItem::new(
                    value_rc,
                )));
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
            && self.peek_ref_rc().is_some_and(|top| {
                top.as_any().downcast_ref::<ExceptionAvm2Item>().is_some()
                    || top
                        .as_any()
                        .downcast_ref::<NewActivationAvm2Item>()
                        .is_some()
            });
        if self.items.is_empty() || peek_is_avm2_special {
            match &mut self.connected_output {
                Some(connected) => connected.push(Node::from_legacy(item)),
                // Java NPEs without a connected output; Rust queues
                // the item instead (documented guard).
                None => self.output_queue.push(Node::from_legacy(item)),
            }
            return;
        }
        let is_exit = is_exit_item(item.as_ref());
        self.output_queue.push(Node::from_legacy(item));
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
        let mut target = OutputSink::Boxes(output);
        self.finish_block_impl(&mut target, make_branch);
    }

    /// Internal finish against the owned connected output
    /// (Java `finishBlock(connectedOutput)` call sites).
    pub(crate) fn finish_block_connected(&mut self, make_branch: bool) {
        let Some(mut connected) = self.connected_output.take() else {
            return;
        };
        {
            let mut target = OutputSink::Nodes(&mut connected);
            self.finish_block_impl(&mut target, make_branch);
        }
        self.connected_output = Some(connected);
    }

    fn finish_block_impl(&mut self, output: &mut OutputSink<'_>, make_branch: bool) {
        if self.do_no_push_items_to_output {
            output.take_queue(&mut self.output_queue);
            return;
        }

        let mut clen = output.len();
        let mut is_exit = false;

        if let Some(last) = self.output_queue.last()
            && self.discards_stack(last.legacy())
        {
            is_exit = true;
        }
        if clen > 0 && output.is_script_end(clen - 1) {
            clen -= 1;
            is_exit |= !self.preserve_stack_on_script_end;
        }
        if clen > 0 && output.is_exit(clen - 1) {
            is_exit = true;
            clen -= 1;
        }
        if clen > 0 && output.is_break(clen - 1) {
            clen -= 1;
        }
        if clen > 0 && output.is_continue(clen - 1) {
            clen -= 1;
        }

        // Collect-then-splice: same order, one tail move.
        let stack_ids: Vec<ItemId> = std::mem::take(&mut self.items);
        let mut retained: Vec<ItemId> = Vec::new();
        let mut wrapped: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for id in stack_ids {
            let (resistant, not_pop) = {
                let arena = self.arena.borrow();
                let item = arena.get(id);
                (
                    make_branch && is_branch_stack_resistant(item),
                    item.as_any().downcast_ref::<PopItem>().is_none(),
                )
            };
            if resistant {
                retained.push(id);
                continue;
            }
            if not_pop {
                let item = self.arena.borrow().take_or_clone(id);
                wrapped.push(if is_exit {
                    item
                } else {
                    Box::new(PushItem::new(item))
                });
            }
        }
        self.items = retained;
        self.ir_items = vec![None; self.items.len()];
        output.splice(clen, wrapped, &mut self.output_queue);
    }

    pub(super) fn discards_stack(&self, item: &dyn GraphTargetItem) -> bool {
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

pub(crate) fn is_branch_stack_resistant(item: &dyn GraphTargetItem) -> bool {
    // Java: `p instanceof BranchStackResistant`. No ported item
    // implements the marker yet (AS1/2 for..in items land with the
    // action slice); register concrete types here as they land.
    let _ = item;
    false
}

enum OutputSink<'a> {
    Boxes(&'a mut Vec<Box<dyn GraphTargetItem>>),
    Nodes(&'a mut Vec<Node>),
}

impl OutputSink<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Boxes(v) => v.len(),
            Self::Nodes(v) => v.len(),
        }
    }

    fn get(&self, i: usize) -> &dyn GraphTargetItem {
        match self {
            Self::Boxes(v) => v[i].as_ref(),
            Self::Nodes(v) => v[i].legacy(),
        }
    }

    fn is_script_end(&self, i: usize) -> bool {
        self.get(i)
            .as_any()
            .downcast_ref::<ScriptEndItem>()
            .is_some()
    }

    fn is_exit(&self, i: usize) -> bool {
        is_exit_item(self.get(i))
    }

    fn is_break(&self, i: usize) -> bool {
        self.get(i).as_any().downcast_ref::<BreakItem>().is_some()
    }

    fn is_continue(&self, i: usize) -> bool {
        self.get(i)
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some()
    }

    fn take_queue(&mut self, queue: &mut Vec<Node>) {
        match self {
            Self::Boxes(v) => v.extend(queue.drain(..).map(Node::into_legacy)),
            Self::Nodes(v) => v.append(queue),
        }
    }

    fn splice(
        &mut self,
        clen: usize,
        wrapped: Vec<Box<dyn GraphTargetItem>>,
        queue: &mut Vec<Node>,
    ) {
        match self {
            Self::Boxes(v) => {
                let tail = v.split_off(clen);
                v.extend(wrapped);
                v.extend(queue.drain(..).map(Node::into_legacy));
                v.extend(tail);
            }
            Self::Nodes(v) => {
                let tail = v.split_off(clen);
                v.extend(wrapped.into_iter().map(Node::from_legacy));
                v.append(queue);
                v.extend(tail);
            }
        }
    }
}
