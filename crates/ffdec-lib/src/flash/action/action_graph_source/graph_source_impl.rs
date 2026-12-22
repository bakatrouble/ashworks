// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `ActionGraphSource`: the
//! `GraphSource` trait impl (layout limit).

use crate::flash::action::action_graph::parts_to_tree::ActionsPartToTreeArgs;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source::{GraphSource, GraphSourceError};
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::ActionGraphSource;
use crate::flash::action::action_graph::ActionGraph;
use crate::flash::action::action_graph::parts_to_tree::actions_part_to_tree;
use crate::graph::item_arena::SourceId;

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

    fn get(&self, pos: i32) -> SourceId {
        let index = usize::try_from(pos).unwrap_or(usize::MAX);
        let borrowed = self.actions.borrow();
        match borrowed.get(index) {
            Some(action) => action.clone_rc(),
            None => panic!("graph source position {pos} out of range"),
        }
    }

    fn try_get(&self, pos: i32) -> Result<SourceId, GraphSourceError> {
        let index =
            usize::try_from(pos).map_err(|_| GraphSourceError::PositionOutOfRange { pos })?;
        match self.actions.borrow().get(index) {
            Some(action) => Ok(action.clone_rc()),
            None => Err(GraphSourceError::PositionOutOfRange { pos }),
        }
    }

    fn try_pos2adr(&self, pos: i32) -> Result<i64, GraphSourceError> {
        let index =
            usize::try_from(pos).map_err(|_| GraphSourceError::PositionOutOfRange { pos })?;
        match self.actions.borrow().get(index) {
            Some(action) => Ok(action.get_address()),
            None => Err(GraphSourceError::PositionOutOfRange { pos }),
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
        output: &mut Vec<ItemId>,
        graph: &GraphContext,
        _part: &GraphPartRef,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        stack: &mut TranslateStack,
        start: i32,
        end: i32,
        static_operation: i32,
        path: Option<&str>,
    ) -> Result<(), GraphPartChangeException> {
        if let Some(hooks) = &graph.hooks
            && let Some(state) = hooks.as_any().downcast_ref::<ActionGraph>()
        {
            return actions_part_to_tree(ActionsPartToTreeArgs {
                state,
                graph,
                output,
                local_data,
                stack,
                actions: &self.actions,
                start,
                end,
                static_operation,
                path: path.unwrap_or(""),
            });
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
