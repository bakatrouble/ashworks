// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check` hook split of `AVM2Graph`: detects
//! chained strict-equality dispatch sequences and
//! forms a `SwitchItem` (Java lines 1997-2274).
//! `getLastPartSourceItem` opcode tests read the
//! instruction at the chain end directly from the
//! AVM2 code (the trait-object source item cannot
//! downcast to its definition; documented
//! equivalent for this source).

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::Stmt;
use crate::ir::print_arena::StmtList;

use super::Avm2Graph;
use super::check_hook_finish::{CheckCollected, CheckFinishArgs};
use super::check_hook_helpers::{CheckRegisterSides, check_impl_register_values};
use crate::graph::loop_::LoopRef;

/// Arguments for [`check_impl`].
pub(super) struct CheckImplArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub current_ret: &'a4 StmtList,
    pub code: &'a5 std::rc::Rc<dyn GraphSource>,
    pub stack: &'a6 mut TranslateStack,
    pub parent: Option<&'a7 GraphPartRef>,
    pub part: &'a8 GraphPartRef,
    pub stop_part: &'a9 [GraphPartRef],
    pub stop_part_kind: &'a10 [StopPartKind],
    pub output: &'a11 StmtList,
    pub current_loop: Option<&'a12 LoopRef>,
}

impl Avm2Graph {
    /// Opcode of the last instruction of a part
    /// chain (Java `getLastPartSourceItem` +
    /// definition test).
    pub(super) fn last_chain_opcode(&self, part: &GraphPartRef) -> Option<i32> {
        let mut current = part.clone();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        loop {
            if contains_part(&visited, &current) {
                return None;
            }
            visited.push(current.clone());
            let (end, next_parts) = {
                let borrowed = current.borrow();
                (borrowed.end, borrowed.next_parts.clone())
            };
            if next_parts.len() == 1 && next_parts[0].borrow().refs.len() == 1 {
                current = next_parts[0].clone();
                continue;
            }
            let code = self.code.borrow();
            return code
                .code
                .get(usize::try_from(end).unwrap_or(0))
                .map(|ins| ins.definition.code);
        }
    }

    pub(super) fn opcode_at(&self, ip: i32) -> Option<i32> {
        let code = self.code.borrow();
        code.code
            .get(usize::try_from(ip).unwrap_or(0))
            .map(|ins| ins.definition.code)
    }

    /// Java `check`.
    #[must_use]
    pub(super) fn check_impl(
        &self,
        args: CheckImplArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ) -> Option<Vec<Stmt>> {
        let CheckImplArgs {
            graph,
            cx,
            current_ret: _current_ret,
            code,
            stack,
            parent: _parent,
            part,
            stop_part,
            stop_part_kind,
            output,
            current_loop: _current_loop,
        } = args;
        let collected = self.check_impl_collect(graph, cx, code, stack, part, output)?;
        let CheckCollected {
            first_set,
            case_values_left,
            case_values_right,
            outs,
            orig_part,
            part,
            case_body_parts,
            branch_num,
            cnt,
            index_switch_part,
            index_bodies_linear,
            mut switched_object,
        } = collected;

        // Non-integer switches first use strict comparisons
        // to select an index and then dispatch through a
        // shared lookupswitch.
        if self.check_impl_linear(
            cx,
            branch_num,
            &case_body_parts,
            index_switch_part.as_ref(),
            index_bodies_linear,
            &part,
        ) {
            stack.push_ir_only(first_set);
            return None;
        }

        // It's not switch, it's an if.
        if case_body_parts.len() == 2
            && Self::check_impl_is_if(graph, cx, code.as_ref(), &orig_part, &case_body_parts[1])
        {
            stack.push_ir_only(first_set);
            return None;
        }
        if case_body_parts.len() < 2 {
            stack.push_ir_only(first_set);
            return None;
        }

        // Determine whether local register is always on the
        // left or on the right side of === operator.
        let CheckRegisterSides {
            case_values_map,
            left_reg,
            right_reg,
        } = check_impl_register_values(
            &case_values_left,
            &case_values_right,
            &outs,
            &mut switched_object,
        );

        if (left_reg < 0 && right_reg < 0) || cnt == 1 {
            stack.push_ir_only(first_set);
            return None;
        }

        Some(self.check_impl_finish(CheckFinishArgs {
            graph: &mut *graph,
            cx: &mut *cx,
            code,
            stack: &mut *stack,
            part: &part,
            branch_num,
            stop_part,
            stop_part_kind,
            output,
            switched_object,
            case_values_map: &case_values_map,
            case_body_parts: &case_body_parts,
        }))
    }
}
