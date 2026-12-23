// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family split of `GraphHooks` (super-trait;
//! see `hooks_trait` module doc).

use crate::hooks::graph_hooks_base::BaseCheckInputs;
use crate::hooks::graph_hooks_base::BaseCheckPartOutputInputs;
use crate::hooks::graph_hooks_base::BaseCheckPartWithOutputInputs;

use crate::GraphContext;
use crate::graph_part::GraphPartRef;
use crate::ir::Stmt;
use crate::loop_::LoopRef;
use crate::print::print_state::PrintCx;
use crate::throw_state::ThrowState;
use crate::translate_stack::TranslateStack;

use crate::hooks::graph_hooks_base::base_check;
use crate::hooks::graph_hooks_base::base_check_part_output;
use crate::hooks::graph_hooks_base::base_check_part_with_output;
use crate::structure::translate_part::base_check_loop;

/// `check`-family hooks (Java `check` /
/// `checkPartOutput` / `checkPartWithOutput` /
/// `checkLoop`).
pub trait GraphHooksCheck {
    /// Java `checkPartOutput`.
    fn check_part_output(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckPartOutputInputs<'_>,
    ) -> bool {
        base_check_part_output(graph, cx, stack, inputs)
    }

    /// Java `check`.
    fn check(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckInputs<'_>,
    ) -> Option<Vec<Stmt>> {
        base_check(graph, cx, stack, inputs)
    }

    /// Java `checkPartWithOutput`.
    fn check_part_with_output(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        inputs: &BaseCheckPartWithOutputInputs<'_>,
    ) -> Option<GraphPartRef> {
        base_check_part_with_output(graph, cx, stack, inputs)
    }

    /// Java `checkLoop` (port-adapted signature).
    fn check_loop(
        &self,
        graph: &GraphContext,
        output: &[Stmt],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<Stmt> {
        base_check_loop(graph, output, part, stop_part, loops, throw_states)
    }
}
