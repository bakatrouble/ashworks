// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.TranslateStack`:
//! the translation stack plus its output-queue bookkeeping.
//!
//! Implemented now: stack storage (`push`/`pop`/`peek`/`get` with
//! Java's empty-stack `PopItem` fallback deferred to the model
//! slice — empty pops return `None` and bump `empty_pop_count`
//! exactly as Java bumps it before returning the pop item),
//! marks, `output_queue`, `clear`, the connected-output setters.
//! `finishBlock`/`popFromOutput`/`moveToStack`/`allowSwap` need
//! `PushItem`/`PopItem`/`TemporaryItem`/`ScriptEndItem`/`ExitItem`
//! discrimination and land with the model-items slice; see the
//! file map (PARTIAL).
//!
//! Java `Stack<GraphTargetItem>` indexed access is bottom-based
//! (`get(0)` is the bottom); `peek_above` mirrors Java
//! `peek(int)`'s `get(size - index)` indexing as written.

use std::collections::HashMap;

use crate::graph::graph_target_item::GraphTargetItem;

/// Stack for translation (Java `TranslateStack extends Stack`).
pub struct TranslateStack {
    items: Vec<Box<dyn GraphTargetItem>>,
    /// Path (Java `path`, private).
    path: Option<String>,
    /// Output queue (Java `outputQueue`).
    pub output_queue: Vec<Box<dyn GraphTargetItem>>,
    /// Empty pop count (Java `emptyPopCount`).
    pub empty_pop_count: i32,
    /// Used by deobfuscation (Java `doNoPushItemsToOutput`).
    pub do_no_push_items_to_output: bool,
    /// A with/try graph ending normally does not end its enclosing
    /// stack scope (Java `preserveStackOnScriptEnd`).
    pub preserve_stack_on_script_end: bool,
    marks: HashMap<String, Box<dyn GraphTargetItem>>,
    /// Size of the connected output when connected (Java
    /// `prevOutputSize`); set by `set_connected_output`.
    pub prev_output_size: usize,
}

impl Clone for TranslateStack {
    /// Java `clone()`: stack items are shared in Java; here each
    /// item is deep-cloned via `clone_box`, and `outputQueue` is
    /// copied (Java copies that list too).
    fn clone(&self) -> Self {
        Self {
            items: self.items.iter().map(|item| item.clone_box()).collect(),
            path: self.path.clone(),
            output_queue: self
                .output_queue
                .iter()
                .map(|item| item.clone_box())
                .collect(),
            empty_pop_count: self.empty_pop_count,
            do_no_push_items_to_output: self.do_no_push_items_to_output,
            preserve_stack_on_script_end: self.preserve_stack_on_script_end,
            marks: self
                .marks
                .iter()
                .map(|(name, item)| (name.clone(), item.clone_box()))
                .collect(),
            prev_output_size: self.prev_output_size,
        }
    }
}

impl std::fmt::Debug for TranslateStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranslateStack")
            .field("len", &self.items.len())
            .field("path", &self.path)
            .field("output_queue_len", &self.output_queue.len())
            .field("empty_pop_count", &self.empty_pop_count)
            .finish_non_exhaustive()
    }
}

impl TranslateStack {
    /// Constructs a new translate stack with the specified path
    /// (Java constructor; `None` mirrors Java `null` path, i.e. no
    /// bounds-check logging/fallback).
    #[must_use]
    pub fn new(path: Option<String>) -> Self {
        Self {
            items: Vec::new(),
            path,
            output_queue: Vec::new(),
            empty_pop_count: 0,
            do_no_push_items_to_output: false,
            preserve_stack_on_script_end: false,
            marks: HashMap::new(),
            prev_output_size: 0,
        }
    }

    /// Gets the path (Java `getPath()`).
    #[must_use]
    pub fn get_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Clears the stack and the output queue (Java `clear()`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.output_queue.clear();
    }

    /// Number of items on the stack (Java `size()`).
    #[must_use]
    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// Whether the stack is empty (Java `isEmpty()`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Pushes an item (Java `push`; the connected-output
    /// `finishBlock` call lands with the model slice).
    pub fn push(&mut self, item: Box<dyn GraphTargetItem>) {
        self.items.push(item);
    }

    /// Pops the top item (Java `pop`). On empty stack with a path
    /// set, Java returns a shared `PopItem` and bumps
    /// `empty_pop_count`; here that returns `None` (the `PopItem`
    /// fallback lands with the model slice) after bumping.
    pub fn pop(&mut self) -> Option<Box<dyn GraphTargetItem>> {
        if let Some(item) = self.items.pop() {
            Some(item)
        } else {
            if self.path.is_some() {
                self.empty_pop_count += 1;
            }
            None
        }
    }

    /// Item at bottom-based index (Java `get(int)`); `None` when
    /// out of bounds with a path set (Java returns the pop item).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&dyn GraphTargetItem> {
        self.items.get(index).map(std::convert::AsRef::as_ref)
    }

    /// Mutable item at bottom-based index.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut (dyn GraphTargetItem + '_)> {
        match self.items.get_mut(index) {
            Some(item) => Some(item.as_mut()),
            None => None,
        }
    }

    /// Top item (Java `peek()`).
    #[must_use]
    pub fn peek(&self) -> Option<&dyn GraphTargetItem> {
        self.items.last().map(std::convert::AsRef::as_ref)
    }

    /// Mutable top item.
    pub fn peek_mut(&mut self) -> Option<&mut (dyn GraphTargetItem + '_)> {
        match self.items.last_mut() {
            Some(item) => Some(item.as_mut()),
            None => None,
        }
    }

    /// Item `index` from the top as Java `peek(int)` computes it:
    /// `get(size - index)` (kept as written in Java, including its
    /// off-by-one relative to a purely top-relative reading).
    #[must_use]
    pub fn peek_from_top(&self, index: usize) -> Option<&dyn GraphTargetItem> {
        if index > self.items.len() {
            return None;
        }
        self.get(self.items.len() - index)
    }

    /// Sets a mark (Java `setMark`).
    pub fn set_mark(&mut self, name: impl Into<String>, value: Box<dyn GraphTargetItem>) {
        self.marks.insert(name.into(), value);
    }

    /// Gets a mark (Java `getMark`).
    #[must_use]
    pub fn get_mark(&self, name: &str) -> Option<&dyn GraphTargetItem> {
        self.marks.get(name).map(std::convert::AsRef::as_ref)
    }

    /// All items, bottom to top.
    #[must_use]
    pub fn items(&self) -> &[Box<dyn GraphTargetItem>] {
        &self.items
    }

    /// Mutable items, bottom to top.
    pub fn items_mut(&mut self) -> &mut Vec<Box<dyn GraphTargetItem>> {
        &mut self.items
    }
}

impl Default for TranslateStack {
    /// Java no-path stack (`new TranslateStack(null)` shape used by
    /// `ScopeStack` when empty is disallowed).
    fn default() -> Self {
        Self::new(None)
    }
}
