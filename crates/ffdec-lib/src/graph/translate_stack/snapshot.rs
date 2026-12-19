// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ownership snapshot of the translate stack at
//! the FLEX-282 cut (Java `makeAllCommands` =
//! `stack.finishBlock(output, true)` inputs):
//! leftover stack items, the output queue, and
//! the `finishBlock` flags. Taken by `mem::take`
//! at the end of the legacy translate phase; the
//! IR boundary drains it (`ir::stack_finish`).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::ir::node::Node;

/// Captured `finishBlock` inputs at the cut.
#[derive(Debug)]
pub struct StackSnapshot {
    /// Leftover stack items, bottom to top.
    pub items: Vec<Box<dyn GraphTargetItem>>,
    /// Queued output items (Java `outputQueue`).
    pub queue: Vec<Node>,
    /// Whether a connected output is bound (Java
    /// `connectedOutput != null` gate).
    pub connected: bool,
    /// Java `doNoPushItemsToOutput`.
    pub do_no_push_items_to_output: bool,
    /// Java `preserveStackOnScriptEnd`.
    pub preserve_stack_on_script_end: bool,
}

impl super::TranslateStack {
    /// Moves the `finishBlock` inputs out of the stack
    /// for the FLEX-282 IR boundary drain (the stack is
    /// dead after the legacy translate phase ends).
    pub fn take_snapshot(&mut self) -> StackSnapshot {
        StackSnapshot {
            items: std::mem::take(&mut self.items),
            queue: std::mem::take(&mut self.output_queue),
            connected: self.connected_output.is_some(),
            do_no_push_items_to_output: self.do_no_push_items_to_output,
            preserve_stack_on_script_end: self.preserve_stack_on_script_end,
        }
    }
}

impl Clone for StackSnapshot {
    fn clone(&self) -> Self {
        Self {
            items: self.items.iter().map(|item| item.clone_box()).collect(),
            queue: self.queue.clone(),
            connected: self.connected,
            do_no_push_items_to_output: self.do_no_push_items_to_output,
            preserve_stack_on_script_end: self.preserve_stack_on_script_end,
        }
    }
}
