// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TranslateStack`: the
//! translation stack plus its output-queue bookkeeping.
//! Split: stack storage and the `PopItem` empty-stack fallback in
//! this file; output-block mechanics (`finishBlock`,
//! `popFromOutput`, `moveToStack`, `allowSwap`, `addToOutput`) in
//! `translate_stack::output`.
//!
//! Rust-forced idiom notes:
//! - Java holds the caller's connected-output list by reference;
//!   here the stack owns it (`set_connected_output` takes it in,
//!   `take_connected_output` hands it back) — `Graph` drains it at
//!   part boundaries. `Graph::stack_set_connected` additionally
//!   records the checkout's origin cell (`connected_origin`):
//!   rebinding the connected output while a checkout is pending
//!   first restores the pending items into their origin cell,
//!   mirroring Java, where rebinding the live list reference
//!   leaves the previous list's items in place.
//! - Java `localData` is a shared `BaseLocalData` reference; here
//!   `Rc<RefCell<dyn BaseLocalData>>`.
//! - The shared `PopItem` fallback instance (Java `getPop()`)
//!   cannot be shared by reference through `&self` accessors, so
//!   `get`/`peek` take `&mut self` and return a stack-owned cached
//!   pop item; `pop()` mints a fresh one per Java's reset
//!   (`pop = null` after an empty pop).
//! - `isDupsOnly`/`isAllTemp` Java helpers are only referenced
//!   from commented-out Java code paths and are not ported.

pub mod ir_carry;
pub mod output;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;
use crate::ir::ExprRef;
use crate::ir::eval::EvalCtx;

/// Stack for translation (Java `TranslateStack extends Stack`).
pub struct TranslateStack {
    items: Vec<Box<dyn GraphTargetItem>>,
    /// IR counterparts aligned with `items` (FLEX-275 S3
    /// producer flip, dual-carry: flipped producers record
    /// their `ExprRef` here at push time; `None` = not yet
    /// flipped / not converted, converted on demand by
    /// `pop_ir`/`peek_ir`). Index-aligned with `items`;
    /// `items_mut` direct mutation desyncs and the next
    /// push heals by dropping IR (conservative reconvert).
    pub ir_items: Vec<Option<ExprRef>>,
    /// Generated-namespace registrations carried across
    /// IR conversions on this stack (converter state).
    pub ir_gen_ns: HashMap<String, DottedChain>,
    /// Memoising IR evaluator for `simplify`/deobfuscator
    /// IR reads on this stack.
    pub ir_eval: EvalCtx,
    /// Rc-conversion memo (computed-value DAG sharing;
    /// see `ir::convert::convert_memoized`).
    pub ir_memo: crate::ir::convert::ConversionMemo,
    /// Path (Java `path`, private).
    path: Option<String>,
    /// Cached fallback pop item (Java `pop` field, lazily created
    /// by `getPop()`).
    pop: Option<Box<PopItem>>,
    /// Connected output owned by the stack (Java
    /// `connectedOutput` list reference).
    pub connected_output: Option<Vec<Box<dyn GraphTargetItem>>>,
    /// Origin cell of the current connected-output checkout
    /// (port-only; see the module doc). Set by
    /// `Graph::stack_set_connected`.
    pub connected_origin: Option<CmdList>,
    /// Preceding output for `popFromOutput` recursion (Java
    /// `precedingOutput` + `precedingOutputStart`).
    pub preceding_output: Option<(Vec<Box<dyn GraphTargetItem>>, usize)>,
    /// Output queue (Java `outputQueue`).
    pub output_queue: Vec<Box<dyn GraphTargetItem>>,
    /// Shared local data (Java `localData`).
    pub local_data: Option<Rc<RefCell<dyn BaseLocalData>>>,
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
    /// Fallback temp counter used when the local-data
    /// cell is mutably borrowed elsewhere (port-only;
    /// Java shares the object freely — see
    /// `pop_from_output_inner`).
    pub fallback_temp_index: i32,
}

impl Clone for TranslateStack {
    /// Java `clone()`: stack items are shared in Java; here each
    /// item is deep-cloned via `clone_box`, and `outputQueue` is
    /// copied (Java copies that list too).
    fn clone(&self) -> Self {
        crate::ir::counters::add_cloned(
            self.items.len()
                + self.output_queue.len()
                + self.connected_output.as_ref().map_or(0, Vec::len)
                + self
                    .preceding_output
                    .as_ref()
                    .map_or(0, |(output, _start)| output.len())
                + self.marks.len(),
        );
        Self {
            items: self.items.iter().map(|item| item.clone_box()).collect(),
            ir_items: self.ir_items.clone(),
            ir_gen_ns: self.ir_gen_ns.clone(),
            ir_eval: EvalCtx::new(),
            ir_memo: std::collections::HashMap::new(),
            path: self.path.clone(),
            pop: None,
            connected_output: self
                .connected_output
                .as_ref()
                .map(|output| output.iter().map(|item| item.clone_box()).collect()),
            // The cloned pending items are copies; the origin
            // cell stays owned by the stack that checked them
            // out (sharing it would duplicate items into the
            // cell on every rebind of a cloned stack).
            connected_origin: None,
            preceding_output: self.preceding_output.as_ref().map(|(output, start)| {
                (output.iter().map(|item| item.clone_box()).collect(), *start)
            }),
            output_queue: self
                .output_queue
                .iter()
                .map(|item| item.clone_box())
                .collect(),
            local_data: self.local_data.clone(),
            empty_pop_count: self.empty_pop_count,
            do_no_push_items_to_output: self.do_no_push_items_to_output,
            preserve_stack_on_script_end: self.preserve_stack_on_script_end,
            marks: self
                .marks
                .iter()
                .map(|(name, item)| (name.clone(), item.clone_box()))
                .collect(),
            prev_output_size: self.prev_output_size,
            fallback_temp_index: self.fallback_temp_index,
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
    /// bounds-check fallback).
    #[must_use]
    pub fn new(path: Option<String>) -> Self {
        Self {
            items: Vec::new(),
            ir_items: Vec::new(),
            ir_gen_ns: HashMap::new(),
            ir_eval: EvalCtx::new(),
            ir_memo: HashMap::new(),
            path,
            pop: None,
            connected_output: None,
            connected_origin: None,
            preceding_output: None,
            output_queue: Vec::new(),
            local_data: None,
            empty_pop_count: 0,
            do_no_push_items_to_output: false,
            preserve_stack_on_script_end: false,
            marks: HashMap::new(),
            prev_output_size: 0,
            fallback_temp_index: 0,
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
        self.ir_items.clear();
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

    /// The shared fallback pop item (Java private `getPop()`),
    /// created on first use.
    pub fn get_pop(&mut self) -> &mut PopItem {
        self.pop
            .get_or_insert_with(|| Box::new(PopItem::fresh_for_stack()))
    }

    /// Sets the connected output (Java `setConnectedOutput`):
    /// takes ownership of the caller's list.
    pub fn set_connected_output(
        &mut self,
        prev_output_size: usize,
        connected_output: Vec<Box<dyn GraphTargetItem>>,
        local_data: Option<Rc<RefCell<dyn BaseLocalData>>>,
    ) {
        // Rebinding while a checkout is pending: restore the
        // pending items into their origin cell first (Java
        // leaves them in the previous list; see module doc).
        if self.connected_output.is_some()
            && let Some(origin) = self.connected_origin.take()
            && let Some(pending) = self.connected_output.take()
        {
            let mut borrowed = origin.borrow_mut();
            let existing = borrowed.take_all();
            for item in pending {
                borrowed.add(item);
            }
            for item in existing {
                borrowed.add(item);
            }
        }
        self.prev_output_size = prev_output_size;
        self.connected_output = Some(connected_output);
        self.local_data = local_data;
    }

    /// Takes the connected output back (Rust ownership counterpart
    /// of Java's shared list; `Graph` drains it per part).
    pub fn take_connected_output(&mut self) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        self.connected_output.take()
    }

    /// Sets the preceding output (Java package-private
    /// `setPrecedingOutput`), taking the list by value.
    pub fn set_preceding_output(&mut self, output: Vec<Box<dyn GraphTargetItem>>, start: usize) {
        self.preceding_output = Some((output, start));
    }

    /// Clears the preceding output (Java `setPrecedingOutput(null, 0)`).
    pub fn clear_preceding_output(&mut self) {
        self.preceding_output = None;
    }

    /// Pushes an item (Java `push`, full semantics in
    /// `translate_stack::output`).
    pub fn push(&mut self, item: Box<dyn GraphTargetItem>) {
        self.push_impl(item);
    }

    /// Pops the top item (Java `pop`, full semantics in
    /// `translate_stack::output`).
    pub fn pop(&mut self) -> Option<Box<dyn GraphTargetItem>> {
        self.pop_impl()
    }

    /// Item at bottom-based index (Java `get(int)`); with a path
    /// set, out-of-bounds returns the fallback pop item (Java
    /// behavior), without a path it returns `None` (Java would
    /// throw `ArrayIndexOutOfBoundsException`).
    #[must_use]
    pub fn get(&mut self, index: usize) -> Option<&dyn GraphTargetItem> {
        if self.path.is_some() && (index >= self.items.len()) {
            return Some(self.get_pop());
        }
        self.items.get(index).map(std::convert::AsRef::as_ref)
    }

    /// Mutable item at bottom-based index.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut (dyn GraphTargetItem + '_)> {
        match self.items.get_mut(index) {
            Some(item) => Some(item.as_mut()),
            None => None,
        }
    }

    /// Top item (Java `peek()`); empty with a path set returns the
    /// fallback pop item.
    #[must_use]
    pub fn peek(&mut self) -> Option<&dyn GraphTargetItem> {
        if self.path.is_some() && self.items.is_empty() {
            return Some(self.get_pop());
        }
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
    pub fn peek_from_top(&mut self, index: usize) -> Option<&dyn GraphTargetItem> {
        if self.path.is_some() && index > self.items.len() {
            return Some(self.get_pop());
        }
        self.get(self.items.len() - index)
    }

    /// Top item without fallback mutation (Java `peek()`
    /// for `&TranslateStack` callers such as stack-count
    /// hooks; the fallback pop item's `getAsLong` is 0,
    /// so an empty stack reading as `None` is numerically
    /// identical for those callers).
    #[must_use]
    pub fn peek_ref(&self) -> Option<&dyn GraphTargetItem> {
        self.items.last().map(std::convert::AsRef::as_ref)
    }

    /// `peek_from_top` without fallback mutation (see
    /// [`Self::peek_ref`]); `None` when out of range.
    #[must_use]
    pub fn peek_from_top_ref(&self, index: usize) -> Option<&dyn GraphTargetItem> {
        let position = self.items.len().checked_sub(index)?;
        self.items.get(position).map(std::convert::AsRef::as_ref)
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

    /// Mutable marked item (Java `getMark` returns the
    /// live item; overrides mutate it, e.g. hiding a
    /// dup-caused setlocal value).
    pub fn get_mark_mut(&mut self, name: &str) -> Option<&mut (dyn GraphTargetItem + 'static)> {
        self.marks.get_mut(name).map(|item| &mut **item)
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

    /// Java `TranslateStack.simplify`: simplify each
    /// stack item in place with no implicit coerce.
    pub fn simplify(&mut self) {
        self.heal_ir_alignment();
        for (item, ir) in self.items.iter_mut().zip(self.ir_items.iter_mut()) {
            *item = item.simplify("");
            if let Some(expr) = ir {
                *expr = crate::ir::simplify::simplify(expr, "", &mut self.ir_eval);
            }
        }
    }
}

impl Default for TranslateStack {
    /// Java no-path stack (`new TranslateStack(null)` shape used by
    /// `ScopeStack` when empty is disallowed).
    fn default() -> Self {
        Self::new(None)
    }
}
