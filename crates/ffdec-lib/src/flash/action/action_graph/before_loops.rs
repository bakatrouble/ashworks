// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.beforeGetLoops` (split from
//! `hooks` for the layout limit): recursive
//! function-entry detection and register-usage
//! construction.

use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;

use super::super::action_register_usage::ActionRegisterUsage;
use super::super::swf5::field::ActionDefineFunction;
use super::super::swf7::field::ActionDefineFunction2;
use super::ActionGraph;
use crate::graph::graph::make_graph::search_part;
use crate::graph::unit_arena::must_source_rc;

pub(super) fn before_get_loops_impl(
    state: &ActionGraph,
    graph: &mut GraphContext,
    all_parts: &[GraphPartRef],
) {
    let source = &state.source;
    let start_ip = graph.start_ip;
    let code_size = source.size();
    if state.inside_function && start_ip > 0 && start_ip < code_size {
        let start_address = source.pos2adr(start_ip);
        let end_address = source.get_actions().borrow().last().map_or(0, |last| {
            last.get_address() + i64::from(last.get_total_action_length())
        });
        let mut ip = start_ip - 1;
        while ip >= 0 {
            let item = source.get(ip);
            let item_rc = must_source_rc(item);
            let any = item_rc.source_as_any();
            let is_define_function = any.downcast_ref::<ActionDefineFunction>().is_some()
                || any.downcast_ref::<ActionDefineFunction2>().is_some();
            if is_define_function && let Some((header, sizes)) = item.container_window() {
                let body_start = item.get_address() + header;
                if body_start <= start_address
                    && body_start + sizes.first().copied().unwrap_or(0) >= end_address
                {
                    if let Some(header_part) = search_part(graph, ip, all_parts) {
                        let mut pending = vec![header_part];
                        while let Some(found) = pending.pop() {
                            if state.add_recursive_function_entry(&found) {
                                pending.extend(found.borrow().refs.iter().cloned());
                            }
                        }
                    }
                    break;
                }
            }
            ip -= 1;
        }
    }
    if state.get_register_usage().is_none() {
        state.set_register_usage(Some(Rc::new(ActionRegisterUsage::new(source, start_ip))));
    }
}
