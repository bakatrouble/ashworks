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

pub mod access;
pub mod ir_carry;
pub mod output;
pub(crate) mod output_pop;
pub(crate) mod output_stmt;
pub(crate) mod sink;
pub mod snapshot;

pub use snapshot::StackSnapshot;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{
    ItemArena, ItemId, ItemRc, UnitArenaGuard, current_arena, open_unit,
};
use crate::graph::model::pop_item::PopItem;
use crate::ir::eval::EvalCtx;
use crate::ir::{ExprRef, node::Node};

/// Stack for translation (Java `TranslateStack extends Stack`).
pub struct TranslateStack {
    /// Unit arena holding every stack item; clones share
    /// the arena handle (slots COW on write).
    arena: Rc<RefCell<ItemArena>>,
    /// Owns the installed unit arena when this stack opened
    /// it (root stacks); clones never own it.
    _unit_guard: Option<UnitArenaGuard>,
    items: Vec<ItemId>,
    /// IR counterparts aligned with `items` (dual-carry;
    /// index-aligned, healed on desync).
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
    /// Cached fallback pop item (Java `pop`, lazy).
    pop: Option<Box<PopItem>>,
    /// Connected output owned by the stack.
    pub connected_output: Option<Vec<Node>>,
    /// Origin cell of the connected-output checkout
    /// (port-only; see module doc).
    pub connected_origin: Option<CmdList>,
    /// IR connected output + its origin cell (step 7).
    pub connected_stmt_output: Option<Vec<crate::ir::Stmt>>,
    pub connected_stmt_origin: Option<crate::ir::print_arena::StmtList>,
    /// Preceding output for `popFromOutput` recursion (Java
    /// `precedingOutput` + `precedingOutputStart`).
    pub preceding_output: Option<(Vec<Node>, usize)>,
    /// Output queue (Java `outputQueue`).
    pub output_queue: Vec<Node>,
    /// Shared local data (Java `localData`).
    pub local_data: Option<Rc<RefCell<dyn BaseLocalData>>>,
    /// Empty pop count (Java `emptyPopCount`).
    pub empty_pop_count: i32,
    /// Used by deobfuscation (Java `doNoPushItemsToOutput`).
    pub do_no_push_items_to_output: bool,
    /// With/try ending does not end enclosing scope.
    pub preserve_stack_on_script_end: bool,
    marks: HashMap<String, ItemId>,
    /// Size of the connected output when connected (Java
    /// `prevOutputSize`); set by `set_connected_output`.
    pub prev_output_size: usize,
    /// Fallback temp counter (port-only; see
    /// `pop_from_output_inner`).
    pub fallback_temp_index: i32,
    /// Conversion-report harvest shared across clones.
    pub conversion_harvest: Rc<RefCell<ir_carry::ConversionHarvest>>,
}

impl Clone for TranslateStack {
    /// Java `clone()`: stack items are shared in Java; here
    /// clones share arena slots (COW on write), restoring the
    /// Java sharing the deep-clone port had lost.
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
            arena: self.arena.clone(),
            _unit_guard: None,
            items: self.items.clone(),
            ir_items: self.ir_items.clone(),
            ir_gen_ns: self.ir_gen_ns.clone(),
            ir_eval: EvalCtx::new(),
            ir_memo: std::collections::HashMap::new(),
            path: self.path.clone(),
            pop: None,
            connected_output: self.connected_output.clone(),
            // The cloned pending items are copies; the origin
            // cell stays owned by the stack that checked them
            // out (sharing it would duplicate items into the
            // cell on every rebind of a cloned stack).
            connected_origin: None,
            connected_stmt_output: self.connected_stmt_output.clone(),
            connected_stmt_origin: None,
            preceding_output: self.preceding_output.clone(),
            output_queue: self.output_queue.clone(),
            local_data: self.local_data.clone(),
            empty_pop_count: self.empty_pop_count,
            do_no_push_items_to_output: self.do_no_push_items_to_output,
            preserve_stack_on_script_end: self.preserve_stack_on_script_end,
            marks: self.marks.clone(),
            prev_output_size: self.prev_output_size,
            fallback_temp_index: self.fallback_temp_index,
            conversion_harvest: self.conversion_harvest.clone(),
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
        let unit_guard = None;
        let arena = if let Some(arena) = current_arena() {
            arena
        } else {
            // The unit arena must outlive this stack: graph
            // printing/conversion after the stack drops (and
            // per-part panic recovery inside `lower`) still
            // resolves item ids through the thread-local
            // current arena. Leak the guard so the arena
            // stays installed for the thread's lifetime
            // (one arena per thread; ids stay valid).
            // Explicit unit owners can still use `open_unit`.
            let (arena, guard) = open_unit();
            std::mem::forget(guard);
            arena
        };
        Self {
            arena,
            _unit_guard: unit_guard,
            items: Vec::new(),
            ir_items: Vec::new(),
            ir_gen_ns: HashMap::new(),
            ir_eval: EvalCtx::new(),
            ir_memo: HashMap::new(),
            path,
            pop: None,
            connected_output: None,
            connected_origin: None,
            connected_stmt_output: None,
            connected_stmt_origin: None,
            preceding_output: None,
            output_queue: Vec::new(),
            local_data: None,
            empty_pop_count: 0,
            do_no_push_items_to_output: false,
            preserve_stack_on_script_end: false,
            marks: HashMap::new(),
            prev_output_size: 0,
            fallback_temp_index: 0,
            conversion_harvest: Rc::new(RefCell::new(ir_carry::ConversionHarvest::default())),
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
        connected_output: Vec<Node>,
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
    pub fn take_connected_output(&mut self) -> Option<Vec<Node>> {
        self.connected_output.take()
    }

    /// Sets the preceding output (Java package-private
    /// `setPrecedingOutput`), taking the list by value.
    pub fn set_preceding_output(&mut self, output: Vec<Node>, start: usize) {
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

    /// Pops the top item as an arena id (see `pop`); the
    /// materialized box is re-allocated into the unit
    /// arena so IR bookkeeping matches `pop_entry_impl`.
    pub fn pop_id(&mut self) -> Option<ItemId> {
        self.pop_entry_impl()
            .map(|(item, _ir)| crate::graph::item_arena::alloc_current(item))
    }

    /// All items, bottom to top, as a materialized view
    /// (transitional: layer 2 replaces it with ItemId access).
    #[must_use]
    pub fn items(&self) -> Vec<ItemRc> {
        let arena = self.arena.borrow();
        self.items.iter().map(|id| arena.get_rc(*id)).collect()
    }

    /// Java `TranslateStack.simplify`: simplify each
    /// stack item in place with no implicit coerce.
    pub fn simplify(&mut self) {
        self.heal_ir_alignment();
        for pos in 0..self.items.len() {
            let id = self.items[pos];
            let rc = self.arena.borrow().get_rc(id);
            let simplified =
                rc.simplify("", crate::graph::item_arena::alloc_current(rc.clone_box()));
            let simplified_box = crate::graph::item_arena::clone_id(simplified);
            self.arena.borrow_mut().replace_in_place(id, simplified_box);
            let ir = &mut self.ir_items[pos];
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
