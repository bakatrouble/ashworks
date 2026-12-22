// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check`-family split of `GraphHooks` (super-trait;
//! see `hooks_trait` module doc).

use crate::graph::graph::print_helpers::BaseCheckArgs;
use crate::graph::graph::print_helpers::BaseCheckPartOutputArgs;
use crate::graph::graph::print_helpers::BaseCheckPartWithOutputArgs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::StmtList;

use super::print_helpers::base_check;
use super::print_helpers::base_check_part_output;
use super::print_helpers::base_check_part_with_output;
use super::translate_part::base_check_loop;

/// `check`-family hooks (Java `check` /
/// `checkPartOutput` / `checkPartWithOutput` /
/// `checkLoop`).
pub trait GraphHooksCheck {
    /// Java `checkPartOutput`.
    #[expect(
        clippy::too_many_arguments,
        reason = "dispatch contract arity shared by every implementor and caller"
    )]
    fn check_part_output(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        current_ret: &StmtList,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        current_loop: Option<&LoopRef>,
        recursion_level: i32,
    ) -> bool {
        base_check_part_output(BaseCheckPartOutputArgs {
            graph,
            cx,
            current_ret,
            stack,
            parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop,
            recursion_level,
        })
    }

    /// Java `check`.
    #[expect(
        clippy::too_many_arguments,
        reason = "dispatch contract arity shared by every implementor and caller"
    )]
    fn check(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        current_ret: &StmtList,
        code: &Rc<dyn GraphSource>,
        stack: &mut TranslateStack,
        parent: Option<&GraphPartRef>,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        output: &StmtList,
        current_loop: Option<&LoopRef>,
    ) -> Option<Vec<crate::ir::Stmt>> {
        base_check(BaseCheckArgs {
            graph,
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
        })
    }

    /// Java `checkPartWithOutput`.
    #[expect(
        clippy::too_many_arguments,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    fn check_part_with_output(
        &self,
        graph: &GraphContext,
        cx: &mut PrintCx<'_>,
        output: &StmtList,
        stack: &mut TranslateStack,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        prev: Option<&GraphPartRef>,
        part: &GraphPartRef,
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        base_check_part_with_output(BaseCheckPartWithOutputArgs {
            graph,
            cx,
            output,
            stack,
            local_data,
            prev,
            part,
            all_parts,
        })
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
