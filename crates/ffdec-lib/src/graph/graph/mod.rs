// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.Graph`: the graph
//! translation driver. Split for the <400-line gate into:
//! `mod` (fields, constructor, init, cache plumbing, hooks,
//! stack/command transfer helpers), `reachability_cache`
//! (cache/context types), `populate` (populateParts/deepCopy/
//! resetGraph), `reachability` (getReachableParts + common-part
//! search), and `make_graph` (makeGraph/flattenJumps/searchPart).
//!
//! The translation core (`translate`, `check`, `printGraph`,
//! `translatePart`, final-process restructuring) lands in the
//! following `Graph` slices — see the file map in
//! `docs/workflow/ffdec-lib-port.md`. Java `InterruptedException`
//! (cancellable-worker) is not modeled anywhere in this crate.

pub mod common_part;
pub mod make_graph;
pub mod populate;
pub mod reachability;
pub mod reachability_cache;

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_exception::GraphException;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::push_item::PushItem;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use reachability_cache::{
    PartBitSet, ReachabilityCache, ReachabilityContext, ReachabilitySourceKey, identity_addr,
};

/// Max reachability cache rows (Java `MAX_REACHABILITY_CACHE_ROWS`).
pub const MAX_REACHABILITY_CACHE_ROWS: usize = 1 << 12;
/// Max reachability contexts (Java `MAX_REACHABILITY_CONTEXTS`).
pub const MAX_REACHABILITY_CONTEXTS: usize = 1 << 10;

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

    reachability_caches: Vec<(ReachabilityContext, ReachabilityCache)>,
    reachability_cache_index: Option<usize>,
    reachability_context: Option<ReachabilityContext>,
    reachability_part_indices: Vec<GraphPartRef>,
    reachability_cache_full: bool,
    reachability_cache_rows: usize,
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
            reachability_caches: Vec::new(),
            reachability_cache_index: None,
            reachability_context: None,
            reachability_part_indices: Vec::new(),
            reachability_cache_full: false,
            reachability_cache_rows: 0,
        }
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

    /// Sub-graphs (Java `getSubGraphs`): empty in the base class
    /// (subclasses override).
    #[must_use]
    pub fn get_sub_graphs(&self) -> Vec<(String, Graph)> {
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
    pub fn check_part(
        &self,
        _local_data: &dyn BaseLocalData,
        _prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
    ) -> Option<GraphPartRef> {
        Some(part.clone())
    }

    /// Checks an IP (Java `checkIp` hook; base identity).
    #[must_use]
    pub fn check_ip(&self, ip: i32) -> i32 {
        ip
    }

    /// Checks the built graph (Java `checkGraph` hook; base
    /// no-op). `&self` here; Java is instance-level too.
    pub fn check_graph(&self, _all_blocks: &[GraphPartRef]) {}

    /// Next parts of a part (Java `getNextParts`; base returns
    /// `part.nextParts`).
    #[must_use]
    pub fn get_next_parts(
        &self,
        _local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Vec<GraphPartRef> {
        part.borrow().next_parts.clone()
    }

    /// Prepares local data for a branch (Java
    /// `prepareBranchLocalData` hook; base identity).
    pub fn prepare_branch_local_data<'a>(
        &self,
        local_data: &'a dyn BaseLocalData,
    ) -> &'a dyn BaseLocalData {
        let _ = self;
        local_data
    }

    /// Backs up walked local data (Java `backupWalkedLocalData`
    /// hook; base has no backup).
    #[must_use]
    pub fn backup_walked_local_data(&self, _local_data: &dyn BaseLocalData) -> Option<()> {
        None
    }

    /// Restores backed-up local data (Java
    /// `restoreWalkedLocalData` hook; base no-op).
    pub fn restore_walked_local_data(&self, _local_data: &dyn BaseLocalData, _backup: Option<()>) {}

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
    pub fn make_all_commands(
        &self,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        stack: &mut TranslateStack,
    ) {
        stack.finish_block_make_branch(commands, true);
    }

    // ---- reachability cache plumbing (Java methods) ----

    fn prepare_reachability_cache(
        &mut self,
        local_data_addr: usize,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        let fresh = ReachabilityContext::new(local_data_addr, loops, throw_states);
        let needs_new = match &self.reachability_context {
            None => true,
            Some(current) => !current.matches(local_data_addr, loops, throw_states),
        };
        if needs_new {
            self.reachability_cache_index = self
                .reachability_caches
                .iter()
                .position(|(known, _)| known.context_equals(&fresh));
            self.reachability_context = Some(fresh);
            if self.reachability_cache_index.is_none()
                && !self.reachability_cache_full
                && self.reachability_caches.len() < MAX_REACHABILITY_CONTEXTS
            {
                self.reachability_caches.push((
                    ReachabilityContext::new(local_data_addr, loops, throw_states),
                    ReachabilityCache::default(),
                ));
                self.reachability_cache_index = Some(self.reachability_caches.len() - 1);
            }
        }
    }

    fn current_cache_mut(&mut self) -> Option<&mut ReachabilityCache> {
        let index = self.reachability_cache_index?;
        self.reachability_caches
            .get_mut(index)
            .map(|(_, cache)| cache)
    }

    /// Cached reachable set from `from`, if computed (Java
    /// `getCachedReachability`).
    pub fn get_cached_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> Option<PartBitSet> {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        self.current_cache_mut()
            .and_then(|cache| cache.get(&key).cloned())
    }

    /// Whether reachability from `from` should be computed and
    /// cached (Java `shouldCacheReachability`; first query for a
    /// source computes uncached, repeats use the cache).
    pub fn should_cache_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> bool {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        if self.reachability_cache_full {
            return false;
        }
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        match self.current_cache_mut() {
            Some(cache) => !cache.mark_queried(key),
            None => false,
        }
    }

    /// Caches a reachable set (Java `cacheReachability`).
    pub fn cache_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        reachable_parts: PartBitSet,
    ) {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        if self.reachability_cache_full {
            return;
        }
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        let is_new = match self.current_cache_mut() {
            Some(cache) => cache.insert(key, reachable_parts),
            None => return,
        };
        if is_new {
            self.reachability_cache_rows += 1;
        }
        if self.reachability_cache_rows >= MAX_REACHABILITY_CACHE_ROWS {
            self.reachability_cache_full = true;
        }
    }

    /// Index of a part in the reachability bit sets, assigning
    /// on first sight (Java `getReachabilityPartIndex`,
    /// identity map).
    pub fn get_reachability_part_index(&mut self, part: &GraphPartRef) -> usize {
        if let Some(index) = self
            .reachability_part_indices
            .iter()
            .position(|known| Rc::ptr_eq(known, part))
        {
            return index;
        }
        let index = self.reachability_part_indices.len();
        self.reachability_part_indices.push(part.clone());
        index
    }

    /// Invalidates all reachability caches (Java
    /// `invalidateReachabilityCache`).
    pub fn invalidate_reachability_cache(&mut self) {
        self.reachability_context = None;
        self.reachability_cache_index = None;
        self.reachability_caches.clear();
        self.reachability_part_indices.clear();
        self.reachability_cache_full = false;
        self.reachability_cache_rows = 0;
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
