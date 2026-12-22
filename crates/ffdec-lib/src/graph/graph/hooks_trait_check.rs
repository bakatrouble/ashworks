// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family split of `GraphHooks` (super-trait;
//! see `hooks_trait` module doc).

use crate::graph::graph::print_helpers::BaseCheckArgs;
use crate::graph::graph::print_helpers::BaseCheckPartOutputArgs;
use crate::graph::graph::print_helpers::BaseCheckPartWithOutputArgs;

use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

use super::print_helpers::base_check;
use super::print_helpers::base_check_part_output;
use super::print_helpers::base_check_part_with_output;
use super::translate_part::base_check_loop;

/// `check`-family hooks (Java `check` /
/// `checkPartOutput` / `checkPartWithOutput` /
/// `checkLoop`).
pub trait GraphHooksCheck {
    /// Java `checkPartOutput`.
    fn check_part_output(
        &self,
        args: BaseCheckPartOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> bool {
        base_check_part_output(args)
    }

    /// Java `check`.
    fn check(
        &self,
        args: BaseCheckArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<Vec<crate::ir::Stmt>> {
        base_check(args)
    }

    /// Java `checkPartWithOutput`.
    fn check_part_with_output(
        &self,
        args: BaseCheckPartWithOutputArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<GraphPartRef> {
        base_check_part_with_output(args)
    }

    /// Java `checkLoop` (port-adapted signature).
    fn check_loop(
        &self,
        graph: &GraphContext,
        output: &[crate::ir::Stmt],
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<crate::ir::Stmt> {
        base_check_loop(graph, output, part, stop_part, loops, throw_states)
    }
}
