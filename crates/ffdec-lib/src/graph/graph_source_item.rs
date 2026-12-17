// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphSourceItem` (interface).
//!
//! Java implementors are the bytecode items (`flash.action.Action`
//! subclasses and `flash.abc.avm2.model.AVM2Item` subclasses) plus
//! `GraphSourceItemContainer`s. `translate` here matches the Java
//! signature; the `InterruptedException` Java declares is not
//! modeled (no cancellable-worker port yet — see file map).

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

/// Item of graph source, usually an instruction (Java
/// `GraphSourceItem`).
pub trait GraphSourceItem: std::fmt::Debug {
    /// Translates the item to target items (Java `translate`).
    fn translate(
        &self,
        local_data: &mut dyn BaseLocalData,
        stack: &mut TranslateStack,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        static_operation: i32,
        path: &str,
    );

    /// Stack items popped by this item (Java `getStackPopCount`).
    fn get_stack_pop_count(&self, local_data: &dyn BaseLocalData, stack: &TranslateStack) -> i32;
    /// Stack items pushed by this item (Java `getStackPushCount`).
    fn get_stack_push_count(&self, local_data: &dyn BaseLocalData, stack: &TranslateStack) -> i32;
    /// Push - pop (Java `getStackDelta` default).
    fn get_stack_delta(&self, local_data: &dyn BaseLocalData, stack: &TranslateStack) -> i32 {
        self.get_stack_push_count(local_data, stack) - self.get_stack_pop_count(local_data, stack)
    }

    /// File offset (Java `getFileOffset()`).
    fn get_file_offset(&self) -> i64;
    /// Whether this item is a jump (Java `isJump()`).
    fn is_jump(&self) -> bool;
    /// Whether this item is a branch (Java `isBranch()`).
    fn is_branch(&self) -> bool;
    /// Whether this item is an exit (throw, return, ...) (Java
    /// `isExit()`).
    fn is_exit(&self) -> bool;
    /// Address (Java `getAddress()`).
    fn get_address(&self) -> i64;
    /// Line offset (Java `getLineOffset()`).
    fn get_line_offset(&self) -> i64;
    /// Branch target IPs (Java `getBranches(GraphSource)`).
    fn get_branches(&self, code: &dyn GraphSource) -> Vec<i32>;
    /// Whether this item is ignored (Java `isIgnored()`).
    fn is_ignored(&self) -> bool;
    /// Sets ignored (Java `setIgnored(boolean, int)`).
    fn set_ignored(&self, ignored: bool, pos: i32);
    /// Whether this is a `DeobfuscatePop` instruction (Java
    /// `isDeobfuscatePop()`).
    fn is_deobfuscate_pop(&self) -> bool;
    /// Line in the high-level source (Java `getLine()`).
    fn get_line(&self) -> i32;
    /// High-level source file name (Java `getFile()`).
    fn get_file(&self) -> String;
    /// Length in bytes (Java `getBytesLength()`).
    fn get_bytes_length(&self) -> i32;
    /// Virtual address (Java `getVirtualAddress()`).
    fn get_virtual_address(&self) -> i64;
    /// Sets virtual address (Java `setVirtualAddress(long)`).
    fn set_virtual_address(&self, virtual_address: i64);

    /// Container window hook for `GraphSource.visit_code`: Java
    /// reaches it only for `Action` items implementing
    /// `GraphSourceItemContainer`; ported container items return
    /// `(header_size, part sizes)` here. Default `None`.
    fn container_window(&self) -> Option<(i64, Vec<i64>)> {
        None
    }

    /// Concrete type as `Any` (supports Java `instanceof`
    /// downcasts on source items, e.g. register-usage
    /// analysis over AS1/2 actions).
    fn source_as_any(&self) -> &dyn std::any::Any;
}
