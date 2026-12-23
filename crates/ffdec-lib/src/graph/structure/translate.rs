// SPDX-License-Identifier: LGPL-3.0-or-later
//! Translation entry of `Graph` (split of `Graph.java`):
//! `translate`, `prepareSecondPass`, `getFinalData`, the
//! populate/loop hooks, and the back-edge computation.
//!
//! Java debug-print branches (`debugPrintAllParts`,
//! `debugPrintLoopList`, both `false` upstream) are omitted.
//! A graph without `init()` yields an empty result here
//! (Java dereferences `heads`).

use crate::graph::graph_part::reachability::LeadsToInputs;
use crate::graph::loop_detector::DetectLoopsInputs;
use crate::graph::print::print_stack_ref::PrintGraphInputs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part_edge::GraphPartEdge;
use crate::graph::graph_target_item::target_base::BudgetSessionGuard;
use crate::graph::hooks::graph_hooks_base::create_translate_stack;
use crate::graph::hooks::hooks_dispatch::final_process_stack;
use crate::graph::hooks::hooks_dispatch::prepare_second_pass;
use crate::graph::hooks::loop_hooks::after_get_loops;
use crate::graph::hooks::loop_hooks::before_get_loops;
use crate::graph::hooks::loop_hooks::clear_loops;
use crate::graph::hooks::loop_hooks::get_final_data;
use crate::graph::hooks::loop_hooks::get_throw_states;
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list, sl_take_items};
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::LoopDetector;
use crate::graph::print::print_stack_ref::print_graph;
use crate::graph::print::print_state::{PrintCx, PrintInputs, PrintOutput};
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::second_pass_exception::SecondPassException;
use crate::graph::structure::populate::populate_parts;
use crate::graph::structure::script_end::process_script_end;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;
use crate::helpers::reference::Reference;

/// First-pass print of [`translate`]; returns the
/// printed statements and found goto labels.
fn first_pass_print(
    graph: &mut GraphContext,
    stack: &mut TranslateStack,
    heads: &[GraphPartRef],
    loops: &mut Vec<LoopRef>,
    inputs: PrintInputs<'_>,
) -> (Vec<crate::graph::ir::Stmt>, Vec<Option<String>>) {
    let mut gotos: Vec<Option<String>> = Vec::new();
    let mut part_codes: Vec<(GraphPartRef, StmtList)> = Vec::new();
    let mut part_code_pos: Vec<(GraphPartRef, i32)> = Vec::new();
    let mut visited: Vec<GraphPartRef> = Vec::new();
    let ret_cell = empty_stmt_list();
    {
        // Nested prints (newfunction renders) budget
        // against this graph's own size; see
        // `BudgetSessionGuard`.
        let _budget_session = BudgetSessionGuard::enter(inputs.all_parts.len());
        let mut cx = PrintCx {
            output: PrintOutput {
                found_gotos: &mut gotos,
                part_codes: &mut part_codes,
                part_code_pos: &mut part_code_pos,
                visited: &mut visited,
                loops,
            },
            inputs,
        };
        let _ = print_graph(
            graph,
            &mut cx,
            stack,
            &PrintGraphInputs {
                parent: None,
                part: heads.first().cloned(),
                stop_part: None,
                stop_part_kind: None,
                ret: Some(ret_cell.clone()),
                recursion_level: 0,
            },
        );
    }
    (sl_take_items(&ret_cell), gotos)
}

pub fn translate(
    graph: &mut GraphContext,
    local_data: &Rc<RefCell<dyn BaseLocalData>>,
    static_operation: i32,
    path: Option<&str>,
) -> Result<Vec<crate::graph::ir::Stmt>, SecondPassException> {
    graph.goto_target_ips.clear();
    let Some(heads) = graph.heads.clone() else {
        return Ok(Vec::new());
    };
    let mut all_parts: Vec<GraphPartRef> = Vec::new();
    for head in &heads {
        populate_parts(head, &mut all_parts);
    }
    after_populate_all_parts(graph, &all_parts);
    let mut stack = create_translate_stack(graph, path);
    let mut throw_states = get_throw_states(graph, local_data, &all_parts);
    before_get_loops(graph, local_data, path, &all_parts, &mut throw_states);
    let code_size = graph.code.as_ref().map_or(0, |code| code.size());
    let detector = LoopDetector::with_code_size(code_size);
    let mut loops: Vec<LoopRef> = Vec::new();
    let (switch_cases, switch_breaks, second_pass_present) = {
        let borrowed = local_data.borrow();
        match borrowed.second_pass_data() {
            Some(data) => (data.switch_cases.clone(), data.switch_breaks.clone(), true),
            None => (Vec::new(), Vec::new(), false),
        }
    };
    detector.detect_loops(DetectLoopsInputs {
        heads: &heads,
        loops: &mut loops,
        throw_states: &throw_states,
        all_parts: &all_parts,
        switch_parts: &switch_cases,
        switch_breaks: &switch_breaks,
        detect_breaks: second_pass_present,
    });
    after_get_loops(graph, local_data, path, &all_parts);
    graph.do_not_process_ifs = !second_pass_present;

    // First pass print.
    let has_empty_stack_pops = Reference::new(false);
    let (mut ret, gotos) = first_pass_print(
        graph,
        &mut stack,
        &heads,
        &mut loops,
        PrintInputs {
            has_empty_stack_pops: &has_empty_stack_pops,
            local_data,
            all_parts: &all_parts,
            throw_states: &mut throw_states,
            static_operation,
            path,
        },
    );

    if !second_pass_present {
        let prepared =
            prepare_second_pass(graph, &*local_data.borrow(), &loops, &throw_states, &ret);
        if let Some(mut second_pass_data) = prepared {
            second_pass_data
                .goto_target_ips
                .extend(graph.goto_target_ips.iter().copied());
            return Err(SecondPassException::with_first_pass_result(
                second_pass_data,
                Some(ret),
            ));
        }
    }

    //  step 6d: `processIfGotos2` runs on
    // the IR at the conversion boundaries.
    //  step 6c: `processIfGotos` and the
    // single-use label un-naming run on the IR at
    // the conversion boundaries; the print-phase
    // goto labels ride along in the captured data.
    // Step-7 flip: `processScriptEnd` runs on the
    // direct-IR tree here (legacy position; see
    // script_end.rs).
    process_script_end(&mut ret);
    let goto_labels: Vec<Option<String>> = gotos;

    //  step 6a: `expandGotos` runs on the
    // IR at the conversion boundaries.
    //  step 5c: `mergeDuplicatedConditionals`
    // runs on the IR at the conversion boundaries.
    //  step 5b: `processIfs` runs on the
    // IR at the conversion boundaries (the legacy
    // fn remains for building-phase callers).
    //  step 5a: `propagateBreaks` and
    // `makeAllCommands` (`stack.finishBlock`) run on
    // the IR at the conversion boundaries; the stack
    // snapshot below carries their inputs. The
    // `finalProcessStack` hook stays here (AS2
    // frame-loaded scope capture reads the legacy
    // list; the capture position moves before the
    // boundary passes, under which the captured
    // direct-value string set is invariant).
    final_process_stack(graph, &mut stack, &mut ret, path);
    //  step 4: resolvePopsAfterExitIfs and
    // promoteUnpoppedPushItems run on the IR at the
    // conversion boundaries (legacy pre-final
    // position preserved).
    let mut final_data = get_final_data(graph, &*local_data.borrow(), loops.clone(), &throw_states);
    // the IR final process at the
    // conversion boundary consumes this data.
    final_data.do_not_process_ifs = graph.do_not_process_ifs;
    final_data.goto_labels = goto_labels;
    {
        let mut harvest = stack.conversion_harvest.borrow_mut();
        final_data.conversion_dup_reads = std::mem::take(&mut harvest.dup_reads);
        final_data.conversion_expr_addrs = std::mem::take(&mut harvest.expr_addrs);
        final_data.conversion_expr_positions = std::mem::take(&mut harvest.expr_positions);
    }
    final_data.stack_snapshot = Some(stack.take_snapshot());
    graph.captured_final_data = Some(final_data);
    // `structureSharedConditionalTails` and
    // `removeUnreachableCommands`,
    // `removeUnreadSetTemporaries`,
    // `handleSetTemporaryDeclarations` (Java
    // Graph.java:1276-1279 tail calls) now run on the
    // IR tree at the conversion boundary
    // (`ir::cond_tails` / `ir::final_passes`, applied in
    // `method_body_tokens_with_names` /
    // `convert_actions_body`); the legacy tree returned
    // here is the pre-tail-pass tree.
    Ok(ret)
}

pub fn base_prepare_second_pass(
    _graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    _loops: &[LoopRef],
    _throw_states: &[ThrowState],
    _list: &[crate::graph::ir::Stmt],
) -> Option<SecondPassData> {
    let mut data = SecondPassData::new();
    data.switch_cases = local_data.switch_cases().to_vec();
    data.switch_breaks = local_data.switch_breaks().to_vec();
    Some(data)
}

pub fn base_get_final_data(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    loops: Vec<LoopRef>,
    _throw_states: &[ThrowState],
) -> FinalProcessLocalData {
    FinalProcessLocalData::new(loops)
}

pub fn after_populate_all_parts(_graph: &GraphContext, _all_parts: &[GraphPartRef]) {}

pub fn base_get_throw_states(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _all_parts: &[GraphPartRef],
) -> Vec<ThrowState> {
    Vec::new()
}

pub fn base_before_get_loops(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _path: Option<&str>,
    _all_parts: &[GraphPartRef],
    _throw_states: &mut [ThrowState],
) {
}

pub fn base_after_get_loops(
    _graph: &GraphContext,
    _local_data: &dyn BaseLocalData,
    _path: Option<&str>,
    _all_parts: &[GraphPartRef],
) {
}

pub fn base_is_part_empty(_graph: &GraphContext, _part: &GraphPartRef) -> bool {
    false
}

#[must_use]
pub fn path_to_string<T: std::fmt::Display>(list: &[T]) -> String {
    let strs: Vec<String> = list.iter().map(ToString::to_string).collect();
    format!("[{}]", strs.join(", "))
}

#[must_use]
pub fn get_unique_part_list(list: &[GraphPartRef]) -> Vec<GraphPartRef> {
    let mut result: Vec<GraphPartRef> = Vec::new();
    for part in list {
        if !contains_part(&result, part) {
            result.push(part.clone());
        }
    }
    result
}

#[must_use]
pub fn get_unique_refs_no_throw(
    part: &GraphPartRef,
    throw_edges: &[GraphPartEdge],
) -> Vec<GraphPartRef> {
    let mut result: Vec<GraphPartRef> = Vec::new();
    for r in part.borrow().refs.clone() {
        let edge = GraphPartEdge::new(r.clone(), part.clone());
        if !throw_edges.iter().any(|known| known.edge_eq(&edge)) && !contains_part(&result, &r) {
            result.push(r);
        }
    }
    result
}

pub fn get_back_edges(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) {
    clear_loops(loops);
    let Some(code) = graph.code.clone() else {
        return;
    };
    for el in loops {
        el.borrow_mut().back_edges.clear();
        let Some(loop_continue) = el.borrow().loop_continue.clone() else {
            continue;
        };
        let unique_refs = get_unique_part_list(&loop_continue.borrow().refs.clone());
        for r in &unique_refs {
            let mut skip = false;
            for el2 in loops {
                let borrowed = el2.borrow();
                if borrowed.phase == 1
                    && borrowed
                        .loop_continue
                        .as_ref()
                        .is_some_and(|cont| Rc::ptr_eq(cont, r))
                {
                    skip = true;
                    break;
                }
            }
            if skip {
                continue;
            }
            if leads_to(LeadsToInputs {
                local_data,
                gr: graph,
                code: code.as_ref(),
                from: &loop_continue,
                part: r,
                loops,
                throw_states,
                first_can_be_loop_continue: false,
            }) {
                el.borrow_mut().back_edges.push(r.clone());
            }
        }
        el.borrow_mut().phase = 1;
    }
    clear_loops(loops);
}
