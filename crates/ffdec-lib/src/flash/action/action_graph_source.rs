// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.action.ActionGraphSource`:
//! the `GraphSource` over an AS1/2 action list.
//!
//! Documented deviations:
//! - The action list and registry maps are shared
//!   `Rc<RefCell<...>>` cells (Java shares the list/map
//!   references with `ActionGraph`).
//! - `translatePart` delegates to
//!   `Action.actionsPartToTree` (ported in
//!   `action_graph::parts_to_tree`, slice 6e-73)
//!   when the graph carries `ActionGraph` hooks;
//!   otherwise the minimal sequential delegation to
//!   each action's `translate` hook stands.
//! - `insToString` returns the Java `toString` form
//!   (Java's default `getASMSource`); PCODE ASM export
//!   lands with the AS2 export slice.
//! - `adr2pos(adr, nearest)` ignores `nearest` exactly
//!   as upstream (the Java 2-arg form always walks to
//!   the nearest address); the SEVERE log lines are
//!   dropped (no logger port).
//! - Out-of-range `get`/`pos2adr` panic (Java
//!   `IndexOutOfBoundsException`), as in
//!   `Avm2GraphSource`.
//! - The address cache is rebuilt lazily and not
//!   invalidated by `set`, as upstream.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

use super::action::Action;
use super::action_list::ActionList;

/// Shared action list cell (Java `List<Action>`).
pub type SharedActions = Rc<RefCell<Vec<Box<dyn Action>>>>;
/// Shared register-name map cell (Java `regNames`).
pub type SharedRegNames = Rc<RefCell<HashMap<i32, String>>>;
/// Shared variable/function map cell (Java
/// `variables`/`functions`).
pub type SharedActionItems = Rc<RefCell<HashMap<String, Box<dyn GraphTargetItem>>>>;

/// AS2 graph source (Java `ActionGraphSource`).
pub struct ActionGraphSource {
    /// Action list (Java `actions`).
    pub actions: SharedActions,
    complete_actions: RefCell<SharedActions>,
    /// SWF version (Java `version`).
    pub version: i32,
    /// Register names (Java `registerNames`).
    pub register_names: SharedRegNames,
    /// Variables (Java `variables`).
    pub variables: SharedActionItems,
    /// Functions (Java `functions`).
    pub functions: SharedActionItems,
    /// Inside a DoInitAction script (Java
    /// `insideDoInitAction`).
    pub inside_do_init_action: bool,
    path: String,
    charset: String,
    start_ip: i32,
    pos_cache: RefCell<Option<Vec<i64>>>,
}

impl std::fmt::Debug for ActionGraphSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionGraphSource")
            .field("actions_count", &self.actions.borrow().len())
            .field("version", &self.version)
            .field("inside_do_init_action", &self.inside_do_init_action)
            .field("path", &self.path)
            .field("charset", &self.charset)
            .field("start_ip", &self.start_ip)
            .finish_non_exhaustive()
    }
}

impl ActionGraphSource {
    /// Constructs the source (Java constructor; the
    /// complete-actions list starts aliased to
    /// `actions`).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    pub fn new(
        path: &str,
        inside_do_init_action: bool,
        actions: SharedActions,
        version: i32,
        register_names: SharedRegNames,
        variables: SharedActionItems,
        functions: SharedActionItems,
        charset: &str,
        start_ip: i32,
    ) -> Self {
        Self {
            complete_actions: RefCell::new(actions.clone()),
            actions,
            version,
            register_names,
            variables,
            functions,
            inside_do_init_action,
            path: path.to_string(),
            charset: charset.to_string(),
            start_ip,
            pos_cache: RefCell::new(None),
        }
    }

    /// Constructs from an owned action vector (the
    /// reader's `ActionList` form).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "Java constructor arity mirrors the upstream signature"
    )]
    pub fn from_actions(
        path: &str,
        inside_do_init_action: bool,
        actions: Vec<Box<dyn Action>>,
        version: i32,
        register_names: SharedRegNames,
        variables: SharedActionItems,
        functions: SharedActionItems,
        charset: &str,
        start_ip: i32,
    ) -> Self {
        Self::new(
            path,
            inside_do_init_action,
            Rc::new(RefCell::new(actions)),
            version,
            register_names,
            variables,
            functions,
            charset,
            start_ip,
        )
    }

    /// Constructs from a reader [`ActionList`]
    /// (version/charset taken from the list).
    #[must_use]
    pub fn from_action_list(
        path: &str,
        inside_do_init_action: bool,
        list: ActionList,
        register_names: SharedRegNames,
        variables: SharedActionItems,
        functions: SharedActionItems,
        start_ip: i32,
    ) -> Self {
        let version = list.version;
        let charset = list.charset.clone();
        Self::from_actions(
            path,
            inside_do_init_action,
            list.actions,
            version,
            register_names,
            variables,
            functions,
            &charset,
            start_ip,
        )
    }

    /// The action list handle (Java `getActions`
    /// returns the live list).
    #[must_use]
    pub fn get_actions(&self) -> SharedActions {
        self.actions.clone()
    }

    /// The complete-actions handle (Java
    /// `getCompleteActions`).
    #[must_use]
    pub fn get_complete_actions(&self) -> SharedActions {
        self.complete_actions.borrow().clone()
    }

    /// Replaces the complete-actions list (Java
    /// `setCompleteActions`).
    pub fn set_complete_actions(&self, complete: SharedActions) {
        *self.complete_actions.borrow_mut() = complete;
    }

    /// Variables handle (Java `getVariables`).
    #[must_use]
    pub fn get_variables(&self) -> SharedActionItems {
        self.variables.clone()
    }

    /// Script path (Java `getPath`).
    #[must_use]
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// Charset (Java `getCharset`).
    #[must_use]
    pub fn get_charset(&self) -> &str {
        &self.charset
    }

    /// Replaces the action at `pos` (Java `set`;
    /// panics out of range like Java's `List.set`).
    pub fn set(&self, pos: i32, action: Box<dyn Action>) {
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        self.actions.borrow_mut()[index] = action;
    }

    fn ensure_cache(&self) {
        if self.pos_cache.borrow().is_none() {
            let cache: Vec<i64> = self
                .actions
                .borrow()
                .iter()
                .map(|action| action.get_address())
                .collect();
            *self.pos_cache.borrow_mut() = Some(cache);
        }
    }
}

impl GraphSource for ActionGraphSource {
    fn start_ip(&self) -> i32 {
        self.start_ip
    }

    fn set_start_ip(&mut self, ip: i32) {
        self.start_ip = ip;
    }

    fn size(&self) -> i32 {
        i32::try_from(self.actions.borrow().len()).unwrap_or(i32::MAX)
    }

    fn get(&self, pos: i32) -> Rc<dyn GraphSourceItem> {
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        let borrowed = self.actions.borrow();
        match borrowed.get(index) {
            Some(action) => action.clone_rc(),
            None => panic!("graph source position {pos} out of range"),
        }
    }

    fn try_get(
        &self,
        pos: i32,
    ) -> Result<Rc<dyn GraphSourceItem>, crate::graph::graph_source::GraphSourceError> {
        let index = usize::try_from(pos).map_err(|_| {
            crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }
        })?;
        match self.actions.borrow().get(index) {
            Some(action) => Ok(action.clone_rc()),
            None => Err(crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }),
        }
    }

    fn try_pos2adr(&self, pos: i32) -> Result<i64, crate::graph::graph_source::GraphSourceError> {
        let index = usize::try_from(pos).map_err(|_| {
            crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }
        })?;
        match self.actions.borrow().get(index) {
            Some(action) => Ok(action.get_address()),
            None => Err(crate::graph::graph_source::GraphSourceError::PositionOutOfRange { pos }),
        }
    }

    fn is_empty(&self) -> bool {
        self.actions.borrow().is_empty()
    }

    fn get_important_addresses(&self) -> HashSet<i64> {
        // Java Action.getActionsAllRefs.
        let mut refs = HashSet::new();
        for action in self.actions.borrow().iter() {
            action.get_ref(&mut refs);
        }
        refs
    }

    fn ins_to_string(&self, pos: i32) -> String {
        let index = usize::try_from(pos).ok();
        index
            .and_then(|i| self.actions.borrow().get(i).map(|a| a.java_to_string()))
            .unwrap_or_default()
    }

    fn adr2pos(&self, adr: i64) -> i32 {
        self.ensure_cache();
        if adr == 0 {
            return 0;
        }
        let cache = self.pos_cache.borrow();
        let Some(cache) = cache.as_ref() else {
            return -1;
        };
        match cache.iter().position(|cached| *cached == adr) {
            Some(position) => i32::try_from(position).unwrap_or(i32::MAX),
            None => {
                if cache.last().is_some_and(|last| adr > *last) {
                    i32::try_from(cache.len()).unwrap_or(i32::MAX)
                } else {
                    // Java logs SEVERE here (dropped).
                    -1
                }
            }
        }
    }

    fn adr2pos_nearest(&self, adr: i64, _nearest: bool) -> i32 {
        // Java's 2-arg form ignores `nearest` (see the
        // module doc); the walk below is upstream's.
        self.ensure_cache();
        if adr == 0 {
            return 0;
        }
        let cache = self.pos_cache.borrow();
        let Some(cache) = cache.as_ref() else {
            return self.size();
        };
        if let Some(position) = cache.iter().position(|cached| *cached == adr) {
            return i32::try_from(position).unwrap_or(i32::MAX);
        }
        if cache.last().is_some_and(|last| adr > *last) {
            return i32::try_from(cache.len()).unwrap_or(i32::MAX);
        }
        for (position, cached) in cache.iter().enumerate() {
            if *cached > adr {
                return i32::try_from(position).unwrap_or(i32::MAX);
            }
        }
        i32::try_from(cache.len()).unwrap_or(i32::MAX)
    }

    fn pos2adr(&self, pos: i32) -> i64 {
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        let borrowed = self.actions.borrow();
        match borrowed.get(index) {
            Some(action) => action.get_address(),
            None => panic!("graph source position {pos} out of range"),
        }
    }

    fn translate_part(
        &self,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        graph: &Graph,
        _part: &GraphPartRef,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        stack: &mut TranslateStack,
        start: i32,
        end: i32,
        static_operation: i32,
        path: Option<&str>,
    ) -> Result<(), GraphPartChangeException> {
        if let Some(hooks) = &graph.hooks
            && let Some(state) = hooks
                .as_any()
                .downcast_ref::<super::action_graph::ActionGraph>()
        {
            return super::action_graph::parts_to_tree::actions_part_to_tree(
                state,
                graph,
                output,
                local_data,
                stack,
                &self.actions,
                start,
                end,
                static_operation,
                path.unwrap_or(""),
            );
        }
        // Minimal sequential delegation (see the module
        // doc). Range is clamped to the action list.
        let size = self.size();
        let lo = start.max(0).min(size);
        let hi = end.max(lo - 1).min(size - 1);
        let path_text = path.unwrap_or("");
        let mut pos = lo;
        while pos <= hi {
            let item = self.get(pos);
            {
                let mut guard = local_data.borrow_mut();
                item.translate(&mut *guard, stack, output, static_operation, path_text);
            }
            pos += 1;
        }
        Ok(())
    }
}
