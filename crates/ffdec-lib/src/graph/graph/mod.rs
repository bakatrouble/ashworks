// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.Graph`:
//! translation driver, split into part-files (see file map).
//!
//! The translation core (`translate`, `check`, `printGraph`,
//! final-process restructuring) lands in following slices —
//! see the file map.

pub mod change_breaks;
pub mod closure_plumbing;
pub mod cmd_list;
pub mod common_part;
pub mod effective_context;
pub mod eliminate_breaks;
pub mod final_process;
pub mod finalize;
pub mod form_if;
pub mod get_loops;
pub mod goto_processing;
pub mod goto_processing_ifs;
pub mod graph_to_string;
pub mod graphreach_memo;
pub mod handle_loop;
pub mod handle_loop_tail;
pub mod handle_loop_transform;
pub mod handle_switch;
pub mod handle_switch_cases;
pub mod hooks;
pub mod hooks_dispatch;
pub mod hooks_trait;
pub mod hooks_trait_check;
pub mod loop_local_data;
pub mod make_graph;
pub mod merge_conditionals;
pub mod pops_temporaries;
pub mod populate;
pub mod print_branches;
pub mod print_graph;
pub mod print_graph_tail;
pub mod print_helpers;
pub mod print_if_branch;
pub mod print_loop_boundary;
pub mod print_stack_ref;
pub mod print_state;
pub mod print_stop_visited;
pub mod print_switch_branch;
pub mod print_translate;
pub mod process_ifs;
pub mod process_switches;
pub mod propagate_breaks;
pub mod propagate_loops;
pub mod reachability;
pub mod reachability_cache;
pub mod reachability_closure;
pub mod reachability_closure_dp;
pub mod reachability_plumbing;
pub mod restructure_while;
pub mod search_helpers;
pub mod translate;
pub mod translate_part;

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_exception::GraphException;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::translate_stack::TranslateStack;
use reachability_cache::{ReachabilityCache, ReachabilityContext};

/// Max reachability cache rows per context (Java
/// `MAX_REACHABILITY_CACHE_ROWS` was a global row cap; a
/// global cap across hundreds of loop-phase contexts filled
/// almost immediately and disabled caching for the rest of
/// the body, FLEX-252 — the per-context cap plus the word
/// budget below bound memory instead, results unchanged).
pub const MAX_REACHABILITY_CACHE_ROWS: usize = 1 << 12;
/// Max total cached reachability bitset words (~64 MiB).
pub const MAX_REACHABILITY_CACHE_WORDS: usize = 1 << 23;
/// Max reachability contexts (Java `MAX_REACHABILITY_CONTEXTS`
/// was 1024; loop-phase snapshots proliferate past that on
/// large bodies and later contexts then never cache,
/// FLEX-252 — the word budget above bounds total memory).
pub const MAX_REACHABILITY_CONTEXTS: usize = 1 << 14;

/// Graph (Java `Graph`).
pub struct Graph {
    /// Graph entry points (Java `heads`, null until `init`).
    pub heads: Option<Vec<GraphPartRef>>,
    /// Graph target dialect (Java `dialect`).
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    /// Graph source code (Java `code`).
    pub code: Option<Rc<dyn GraphSource>>,
    /// Exceptions in the graph (Java `exceptions`).
    exceptions: Vec<GraphException>,
    /// Graph start IP (Java `startIp`).
    pub start_ip: i32,
    /// Do not process ifs (Java `doNotProcessIfs`).
    pub do_not_process_ifs: bool,
    /// Skip in-translate `finalProcessAll` (FLEX-282 D3
    /// seam; see ffdec-structuring-ir-design.md §9).
    pub skip_final_process: bool,
    /// Skip only base `finalProcess` (FLEX-282 D3 seam;
    /// deleted with `skip_final_process` when AS2 lands).
    pub skip_base_final_process: bool,
    /// Final-process data captured at the skip point
    /// (Java `getFinalData` result) for the IR boundary.
    pub captured_final_data: Option<crate::flash::final_process_local_data::FinalProcessLocalData>,
    /// Instruction positions targeted by unstructured jumps
    /// (Java `gotoTargetIps`).
    pub goto_target_ips: std::collections::HashSet<i32>,
    /// Subclass hook overrides (Java virtual dispatch to
    /// subclasses such as `AVM2Graph`); `None` = base
    /// `Graph` behavior via the `base_*` methods.
    pub hooks: Option<Rc<dyn hooks_trait::GraphHooks>>,

    reachability_caches: Vec<(ReachabilityContext, ReachabilityCache)>,
    reachability_cache_index: Option<usize>,
    reachability_context: Option<ReachabilityContext>,
    reachability_part_indices: Vec<GraphPartRef>,
    /// Pointer -> index mirror of `reachability_part_indices`
    /// (Java identity map); the vec keeps the parts alive so
    /// addresses stay unique while indexed (FLEX-248).
    reachability_part_index_by_ptr:
        std::collections::HashMap<usize, usize, crate::graph::fast_hasher::FastBuildHasher>,
    reachability_cache_words: usize,
    /// Monotone tick for closure LRU eviction (FLEX-257).
    closure_tick: u64,
    /// Total backing words of retained closures (FLEX-257).
    closure_words: usize,
    /// Effective contexts for closures, by id (FLEX-257).
    effective_contexts: Vec<effective_context::EffectiveContext>,
    /// Effective-context ids by snapshot hash (FLEX-257).
    effective_by_hash:
        std::collections::HashMap<u64, Vec<usize>, crate::graph::fast_hasher::FastBuildHasher>,
    /// Effective-context id per reachability cache slot,
    /// resolved lazily (FLEX-257).
    slot_effective: Vec<Option<usize>>,
    /// `leadsTo` misses per effective context (FLEX-257).
    effective_misses: Vec<u32>,
    /// Transitive closures by effective-context id (FLEX-257).
    closures: reachability_cache::ClosureStore,
    /// Effective contexts whose closure build aborted
    /// (FLEX-257).
    closure_tried: std::collections::HashSet<usize, crate::graph::fast_hasher::FastBuildHasher>,
    /// Effective-context id of the current `leadsTo` call
    /// (FLEX-257).
    closure_eff_current: Option<usize>,
    /// Memoized `Graph.getReachableParts` results (FLEX-257).
    graphreach_memo: graphreach_memo::GraphReachMemo,
    /// Part refs retained in the graph-reach memo (FLEX-257).
    graphreach_memo_refs: usize,
}

impl Graph {
    /// Constructs a new graph (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        code: Option<Rc<dyn GraphSource>>,
        exceptions: Vec<GraphException>,
        start_ip: i32,
    ) -> Self {
        Self {
            heads: None,
            dialect,
            code,
            exceptions,
            start_ip,
            do_not_process_ifs: false,
            skip_final_process: false,
            skip_base_final_process: false,
            captured_final_data: None,
            goto_target_ips: std::collections::HashSet::new(),
            hooks: None,
            reachability_caches: Vec::new(),
            reachability_cache_index: None,
            reachability_context: None,
            reachability_part_indices: Vec::new(),
            reachability_part_index_by_ptr: crate::graph::fast_hasher::fast_hash_map(),
            reachability_cache_words: 0,
            closure_tick: 0,
            closure_words: 0,
            effective_contexts: Vec::new(),
            effective_by_hash: crate::graph::fast_hasher::fast_hash_map(),
            slot_effective: Vec::new(),
            effective_misses: Vec::new(),
            closures: crate::graph::fast_hasher::fast_hash_map(),
            closure_tried: std::collections::HashSet::default(),
            closure_eff_current: None,
            graphreach_memo: crate::graph::fast_hasher::fast_hash_map(),
            graphreach_memo_refs: 0,
        }
    }

    /// Constructs a graph with subclass hooks installed
    /// (Java subclass constructor, e.g. `AVM2Graph`).
    #[must_use]
    pub fn new_with_hooks(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        code: Option<Rc<dyn GraphSource>>,
        exceptions: Vec<GraphException>,
        start_ip: i32,
        hooks: Rc<dyn hooks_trait::GraphHooks>,
    ) -> Self {
        let mut graph = Self::new(dialect, code, exceptions, start_ip);
        graph.hooks = Some(hooks);
        graph
    }

    /// The graph source (Java `getGraphCode`).
    #[must_use]
    pub fn get_graph_code(&self) -> Option<&Rc<dyn GraphSource>> {
        self.code.as_ref()
    }

    /// Graph exceptions (Java `getExceptions`).
    #[must_use]
    pub fn get_exceptions(&self) -> &Vec<GraphException> {
        &self.exceptions
    }

    /// Base `getSubGraphs` (Java base body: empty).
    #[must_use]
    pub fn base_get_sub_graphs(&self) -> Vec<(String, Graph)> {
        Vec::new()
    }

    /// Initializes the graph (Java `init`): builds entry parts
    /// via `make_graph`.
    pub fn init(&mut self, _local_data: &dyn BaseLocalData) {
        if self.heads.is_some() {
            return;
        }
        let heads = match &self.code {
            Some(code) => {
                let code = code.clone();
                let exceptions = self.exceptions.clone();
                self.make_graph(&code, &mut Vec::new(), &exceptions)
            }
            None => Vec::new(),
        };
        self.heads = Some(heads);
        self.invalidate_reachability_cache();
    }

    /// Checks a part, possibly substituting another (Java
    /// `checkPart` hook; base returns the part unchanged).
    pub fn base_check_part(
        &self,
        _local_data: &dyn BaseLocalData,
        _prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        Some(part.clone())
    }

    /// Base `checkIp` (Java base body: identity).
    #[must_use]
    pub fn base_check_ip(&self, ip: i32) -> i32 {
        ip
    }

    /// Checks the built graph (Java `checkGraph` hook; base
    /// no-op). `&self` here; Java is instance-level too.
    pub fn base_check_graph(&self, _all_blocks: &[GraphPartRef]) {}

    /// Next parts of a part (Java `getNextParts`; base returns
    /// `part.nextParts`).
    #[must_use]
    pub fn base_get_next_parts(
        &self,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Vec<GraphPartRef> {
        part.borrow().next_parts.clone()
    }

    /// Prepares local data for a branch (Java
    /// `prepareBranchLocalData` hook; base identity:
    /// the same shared cell).
    pub fn base_prepare_branch_local_data(
        &self,
        local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
    ) -> Rc<std::cell::RefCell<dyn BaseLocalData>> {
        let _ = self;
        local_data.clone()
    }

    /// Backs up walked local data (Java
    /// `backupWalkedLocalData` hook returning
    /// `Object`; base has no backup).
    #[must_use]
    pub fn base_backup_walked_local_data(
        &self,
        _local_data: &dyn BaseLocalData,
    ) -> Option<Box<dyn std::any::Any>> {
        None
    }

    /// Restores backed-up local data (Java
    /// `restoreWalkedLocalData` hook; base no-op).
    pub fn base_restore_walked_local_data(
        &self,
        _local_data: &Rc<std::cell::RefCell<dyn BaseLocalData>>,
        _backup: Option<Box<dyn std::any::Any>>,
    ) {
    }

    /// Source items of a part, following single-ref chains
    /// (Java `getPartItems`).
    #[must_use]
    pub fn get_part_items(&self, part: &GraphPartRef) -> Vec<Rc<dyn GraphSourceItem>> {
        let mut ret: Vec<Rc<dyn GraphSourceItem>> = Vec::new();
        let Some(code) = &self.code else {
            return ret;
        };
        let mut current = part.clone();
        loop {
            let (height, next) = {
                let borrowed = current.borrow();
                let next = if borrowed.next_parts.len() == 1
                    && borrowed.next_parts[0].borrow().refs.len() == 1
                {
                    Some(borrowed.next_parts[0].clone())
                } else {
                    None
                };
                (borrowed.get_height(), next)
            };
            for i in 0..height {
                let pos = current.borrow().get_pos_at(i);
                if pos < code.size() && pos >= 0 {
                    let item = code.get(pos);
                    if !item.is_jump() {
                        ret.push(item);
                    }
                }
            }
            match next {
                Some(next_part) => current = next_part,
                None => break,
            }
        }
        ret
    }

    /// Moves trailing push items to the stack (Java static
    /// `makeAllStack`). Java pushes each push's raw `value`;
    /// here the value is cloned (owned boxes cannot move out of
    /// the removed item while it is a trait object).
    pub fn make_all_stack(
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        let mut pcnt = 0;
        for command in commands.iter().rev() {
            if command.as_any().downcast_ref::<PushItem>().is_some() {
                pcnt += 1;
            } else {
                break;
            }
        }
        let split_at = commands.len() - pcnt;
        let trailing: Vec<Box<dyn GraphTargetItem>> = commands.drain(split_at..).collect();
        for item in trailing {
            if let Some(push) = item.as_any().downcast_ref::<PushItem>()
                && let Some(value) = push.value()
            {
                stack.push(value.clone_box());
            }
        }
    }

    /// Moves all stack items to commands (Java `makeAllCommands`).
    pub fn base_make_all_commands(
        &self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        stack.finish_block_make_branch(commands, true);
    }
}

impl std::fmt::Debug for Graph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Graph")
            .field("heads", &self.heads.as_ref().map(Vec::len))
            .field("start_ip", &self.start_ip)
            .field("exceptions", &self.exceptions.len())
            .finish_non_exhaustive()
    }
}
