// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ownership snapshot of the translate stack at
//! the cut (Java `makeAllCommands` =
//! `stack.finishBlock(output, true)` inputs):
//! leftover stack items, the output queue, and
//! the `finishBlock` flags. Taken by `mem::take`
//! at the end of the legacy translate phase; the
//! IR boundary drains it (`ir::stack_finish`).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemRc;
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
    /// Item at bottom-based index.
    #[must_use]
    pub fn item_at_rc(&self, index: usize) -> Option<ItemRc> {
        self.items
            .get(index)
            .map(|id| self.arena.borrow().get_rc(*id))
    }

    /// Removes the item at `index` (Java list-removal shape
    /// of the former `items_mut().remove(i)`), returning an
    /// owned copy. Panics out of bounds like `Vec::remove`.
    pub fn remove_item(&mut self, index: usize) -> Box<dyn GraphTargetItem> {
        let id = self.items.remove(index);
        self.arena.borrow().take_or_clone(id)
    }

    /// Moves the `finishBlock` inputs out of the stack
    /// for the IR boundary drain (the stack is
    /// dead after the legacy translate phase ends).
    pub fn take_snapshot(&mut self) -> StackSnapshot {
        StackSnapshot {
            items: std::mem::take(&mut self.items)
                .into_iter()
                .map(|id| self.arena.borrow().take_or_clone(id))
                .collect(),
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
