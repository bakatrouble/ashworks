// SPDX-License-Identifier: LGPL-3.0-or-later
//! `beforeGetLoops` / `afterGetLoops` /
//! `getIgnoredSwitches` split of `AVM2Graph`.
//! Out-of-range instruction accesses that would
//! throw in Java are guarded (port continues);
//! `defaultWays` values port as `Option<i32>`.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::throw_state::ThrowState;

use super::Avm2Graph;
use super::ignored_switches::is_finally_exception;
use super::local_regs_usage::calculate_local_regs_usage;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::FastHashSet;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::graph::make_graph::search_part;

impl Avm2Graph {
    /// Java `beforeGetLoops`.
    pub(super) fn before_get_loops_impl(
        &self,
        graph: &mut GraphContext,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        _path: Option<&str>,
        all_parts: &[GraphPartRef],
        throw_states: &mut [ThrowState],
    ) {
        let mut borrowed = local_data.borrow_mut();
        let Some(avm2_local_data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() else {
            return;
        };
        let Some(body) = &self.body else {
            return;
        };
        let code = self.code.borrow();
        for (index, exception) in body.exceptions.iter().enumerate() {
            let e = i32::try_from(index).unwrap_or(i32::MAX);
            if is_finally_exception(exception)
                && let Ok(pos) = code.adr2pos(i64::from(exception.target_offset))
                && let Some(part) = search_part(graph, pos, all_parts)
            {
                avm2_local_data.finally_target_parts.insert(e, part);
            }
        }
        drop(code);
        self.get_ignored_switches_impl(graph, avm2_local_data, all_parts, throw_states);
        let integer_switches_ips: HashSet<i32> = avm2_local_data
            .ignored_switches
            .values()
            .map(|part| part.borrow().end)
            .collect();

        let finally_targets: Vec<GraphPartRef> = avm2_local_data
            .finally_jumps
            .iter()
            .map(|(_, target)| target.clone())
            .collect();
        for finally_switch_target in &finally_targets {
            if !avm2_local_data
                .default_parts
                .values()
                .any(|part| part_eq(part, finally_switch_target))
            {
                for throw_state in throw_states.iter_mut() {
                    throw_state
                        .throwing_parts
                        .retain(|part| !part_eq(part, finally_switch_target));
                }
            }
        }

        let usage_map = {
            let code = self.code.borrow();
            calculate_local_regs_usage(
                graph,
                &code.code,
                throw_states,
                avm2_local_data,
                &integer_switches_ips,
                all_parts,
            )
        };
        let mut converted: FastHashMap<i32, FastHashSet<i32>> = fast_hash_map();
        for (key, values) in usage_map {
            converted.insert(key, values.into_iter().collect());
        }
        *avm2_local_data.set_local_pos_to_get_local_pos.borrow_mut() = converted;
        avm2_local_data.in_get_loops = true;
    }
}

impl Avm2Graph {
    /// Java `afterGetLoops` body.
    pub(super) fn after_get_loops_impl(&self, local_data: &Rc<RefCell<dyn BaseLocalData>>) {
        let _ = self;
        let mut borrowed = local_data.borrow_mut();
        if let Some(avm2_data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
            avm2_data.in_get_loops = false;
        }
    }
}
