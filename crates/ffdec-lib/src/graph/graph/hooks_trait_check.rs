// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family split of `GraphHooks` (super-trait;
//! see `hooks_trait` module doc).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

/// `check`-family hooks (Java `check` /
/// `checkPartOutput` / `checkPartWithOutput` /
/// `checkLoop`).
pub trait GraphHooksCheck {
    /// Java `checkPartOutput`.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 21-argument Java checkPartOutput hook"
    )]
    fn check_part_output(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        current_loop: Option<&LoopRef>,
        recursion_level: i32,
    ) -> bool {
        graph.base_check_part_output(
            cx,
            current_ret,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop,
            recursion_level,
        )
    }

    /// Java `check`.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java check hook signature (PrintCx-bundled)"
    )]
    fn check(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        current_ret: &CmdList,
        code: &Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &CmdList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        graph.base_check(
            cx,
            current_ret,
            code,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            output,
            current_loop,
        )
    }

    /// Java `checkPartWithOutput`.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java checkPartWithOutput signature"
    )]
    fn check_part_with_output(
        &self,
        graph: &Graph,
        output: &CmdList,
        stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        graph.base_check_part_with_output(output, stack, local_data, prev, part, all_parts)
    }

    /// Java `checkLoop` (port-adapted signature).
    fn check_loop(
        &self,
        graph: &Graph,
        output: &[Box<dyn GraphTargetItem>],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<Box<dyn GraphTargetItem>> {
        graph.base_check_loop(output, part, stop_part, loops, throw_states)
    }
}
