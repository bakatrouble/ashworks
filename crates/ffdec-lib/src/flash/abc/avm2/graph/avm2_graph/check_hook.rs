// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check` hook split of `AVM2Graph`: detects
//! chained strict-equality dispatch sequences and
//! forms a `SwitchItem` (Java lines 1997-2274).
//! `getLastPartSourceItem` opcode tests read the
//! instruction at the chain end directly from the
//! AVM2 code (the trait-object source item cannot
//! downcast to its definition; documented
//! equivalent for this source).

use crate::flash::abc::avm2::graph::avm2_graph::check_collect::CollectCaseBodiesArgs;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph::GraphContext;
use crate::graph::graph::handle_loop::stmt_cond_expr;
use crate::graph::graph::handle_switch::HandleSwitchArgs;
use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::reachability::LeadsToArgs;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_snapshot, sl_take_items};
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

use super::Avm2Graph;
use super::check_hook_helpers::{opt_part_eq, register_sides, strict_sides};
use crate::graph::graph::handle_switch::handle_switch;
use crate::graph::graph::hooks::make_all_commands_stmt;
use crate::graph::graph::print_graph::print_graph_inner;
use crate::graph::graph::print_helpers::part_is_loop_cont_bre_pre;
use crate::graph::graph_part::reachability::leads_to;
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
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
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
        let next_len = part.borrow().next_parts.len();
        if next_len != 2 || stack.is_empty() {
            return None;
        }
        let ld = cx.ir_ld();
        let dialect = cx.dialect();
        let peek_is_strict = {
            let peeked = stack.peek_ir(&ld, dialect)?;
            matches!(
                peeked.kind,
                ExprKind::Binary {
                    op: crate::ir::BinOp::StrictEq | crate::ir::BinOp::StrictNeq,
                    ..
                }
            )
        };
        if !peek_is_strict {
            return None;
        }
        let mut switched_object: Option<ExprRef> = {
            let borrowed = output.borrow();
            match borrowed.items().last() {
                Some(Stmt::AssignLocal { value, .. }) => value.clone(),
                _ => None,
            }
        };

        let first_set = stack.pop_ir(&ld, dialect)?;
        let (first_left, first_right) = strict_sides(&first_set)?;
        let mut case_values_left: Vec<ExprRef> = vec![first_left];
        let mut case_values_right: Vec<ExprRef> = vec![first_right];
        let mut outs: Vec<Vec<Stmt>> = vec![Vec::new()];

        let orig_part = part.clone();
        let mut part = part.clone();
        let mut case_body_parts: Vec<GraphPartRef> = Vec::new();
        let end_opcode = self.opcode_at(part.borrow().end);
        let mut branch_num: usize;
        if end_opcode == Some(avm2_instructions::IfStrictNe) {
            branch_num = 0;
            case_body_parts.push(part.borrow().next_parts[1].clone());
        } else {
            branch_num = 1;
            case_body_parts.push(part.borrow().next_parts[0].clone());
        }
        let mut cnt: i32 = 1;
        let index_switch_part = self.get_index_lookup_switch_target(&case_body_parts[0]);
        let mut index_bodies_linear = index_switch_part.is_some();

        let collected = self.collect_case_bodies(CollectCaseBodiesArgs {
            graph,
            cx,
            code,
            stack,
            part: &part,
            branch_num,
            case_body_parts: std::mem::take(&mut case_body_parts),
            index_switch_part: index_switch_part.as_ref(),
            index_bodies_linear,
            case_values_left: std::mem::take(&mut case_values_left),
            case_values_right: std::mem::take(&mut case_values_right),
            outs: std::mem::take(&mut outs),
            cnt,
        });
        part = collected.part;
        branch_num = collected.branch_num;
        cnt = collected.cnt;
        case_body_parts = collected.case_body_parts;
        index_bodies_linear = collected.index_bodies_linear;
        case_values_left = collected.case_values_left;
        case_values_right = collected.case_values_right;
        outs = collected.outs;

        // Non-integer switches first use strict comparisons
        // to select an index and then dispatch through a
        // shared lookupswitch.
        let lookup_switch_part = self.get_linear_lookup_switch_target(&case_body_parts[0]);
        let simple_index_selection = cx.loops.is_empty()
            && cx.throw_states.is_empty()
            && index_bodies_linear
            && part
                .borrow()
                .next_parts
                .get(branch_num)
                .is_some_and(|next| {
                    opt_part_eq(
                        self.get_index_lookup_switch_target(next).as_ref(),
                        index_switch_part.as_ref(),
                    )
                });
        if let Some(lookup_part) = &lookup_switch_part
            && !simple_index_selection
        {
            let mut all_linear = true;
            for case_body_part in &case_body_parts {
                if !self
                    .get_linear_lookup_switch_target(case_body_part)
                    .is_some_and(|found| part_eq(&found, lookup_part))
                {
                    all_linear = false;
                    break;
                }
            }
            if all_linear
                && part
                    .borrow()
                    .next_parts
                    .get(branch_num)
                    .is_some_and(|next| self.all_paths_reach_lookup_switch(next, lookup_part))
            {
                stack.push_ir_only(first_set);
                return None;
            }
        }

        // It's not switch, it's an if.
        if case_body_parts.len() == 2 {
            let mut is_if = false;
            for reference in part.borrow().refs.clone() {
                if !part_eq(&reference, &orig_part) {
                    let borrowed = cx.local_data.borrow();
                    if !leads_to(LeadsToArgs {
                        local_data: &*borrowed,
                        gr: graph,
                        code: code.as_ref(),
                        from: &orig_part,
                        part: &reference,
                        loops: cx.loops,
                        throw_states: cx.throw_states,
                        first_can_be_loop_continue: false,
                    }) {
                        is_if = true;
                        break;
                    }
                }
            }
            if !is_if {
                for reference in case_body_parts[1].borrow().refs.clone() {
                    if !part_eq(&reference, &orig_part) {
                        let borrowed = cx.local_data.borrow();
                        if !leads_to(LeadsToArgs {
                            local_data: &*borrowed,
                            gr: graph,
                            code: code.as_ref(),
                            from: &orig_part,
                            part: &reference,
                            loops: cx.loops,
                            throw_states: cx.throw_states,
                            first_can_be_loop_continue: false,
                        }) {
                            is_if = true;
                            break;
                        }
                    }
                }
            }
            if is_if {
                stack.push_ir_only(first_set);
                return None;
            }
        }
        if case_body_parts.len() < 2 {
            stack.push_ir_only(first_set);
            return None;
        }

        // Determine whether local register is always on the
        // left or on the right side of === operator.
        let (left_reg, right_reg) = register_sides(&case_values_left, &case_values_right);
        let mut case_values_map: Vec<ExprRef> = case_values_left.clone();
        let local_expr = |reg: i32| {
            Expr::new(ExprKind::Local {
                reg,
                computed: None,
                ty: None,
                declared_ty: None,
            })
        };
        if left_reg >= 0 {
            switched_object = Some(local_expr(left_reg));
            case_values_map.clone_from(&case_values_right);
        } else if right_reg >= 0 {
            switched_object = Some(local_expr(right_reg));
        }

        for i in 0..case_values_map.len() {
            if !outs[i].is_empty() {
                let mut exprs: Vec<ExprRef> = outs[i].iter().map(stmt_cond_expr).collect();
                exprs.push(case_values_map[i].clone());
                case_values_map[i] = Expr::new(ExprKind::Comma(exprs));
            }
        }

        if (left_reg < 0 && right_reg < 0) || cnt == 1 {
            stack.push_ir_only(first_set);
            return None;
        }

        let next_part = part.borrow().next_parts[branch_num].clone();
        part = next_part;
        let mut default_part = part.clone();
        let default_is_jump = {
            let start = default_part.borrow().start;
            start < code.size() && self.opcode_at(start) == Some(avm2_instructions::Jump)
        };
        if default_is_jump
            && default_part.borrow().refs.len() == 1
            && !part_is_loop_cont_bre_pre(graph, &default_part, cx.loops, cx.throw_states)
        {
            let next_part = default_part.borrow().next_parts.first().cloned();
            if let Some(next) = next_part {
                default_part = next;
            }
        }

        // makeAllCommands(output, stack)
        {
            let mut items = sl_take_items(output);
            make_all_commands_stmt(graph, cx, &mut items, stack);
            sl_extend_plain(output, items);
        }
        let (switch_stmt, next_ref, ti_ref) = handle_switch(HandleSwitchArgs {
            graph,
            cx,
            switched_object: switched_object.unwrap_or_else(|| {
                Expr::new(ExprKind::Opaque {
                    name: std::rc::Rc::from("AnyItem"),
                    rendered: std::rc::Rc::from(""),
                    prec: 0,
                })
            }),
            stack,
            stop_part,
            stop_part_kind,
            case_values_map: &case_values_map,
            default_part: &default_part,
            case_body_parts_in: &case_body_parts,
            recursion_level: 0,
        });
        let mut ret_items: Vec<Stmt> = sl_snapshot(output);
        ret_items.push(switch_stmt);
        if let Some(next_part) = next_ref {
            if let Some(ti_item) = ti_ref {
                ret_items.push(ti_item);
            } else {
                let ret_cell = print_graph_inner(PrintGraphInnerArgs {
                    graph,
                    cx,
                    stack_in: stack,
                    parent_in: None,
                    part_in: Some(next_part),
                    stop_part_in: Some(stop_part.to_vec()),
                    stop_part_kind_in: Some(stop_part_kind.to_vec()),
                    ret_in: None,
                    recursion_level: 0,
                });
                ret_items.extend(sl_take_items(&ret_cell));
            }
        }
        Some(ret_items)
    }
}
