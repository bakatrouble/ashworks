// SPDX-License-Identifier: LGPL-3.0-or-later
//! Translation entry of `Graph` (split of `Graph.java`):
//! `translate`, `prepareSecondPass`, `getFinalData`, the
//! populate/loop hooks, and the back-edge computation.
//!
//! Java debug-print branches (`debugPrintAllParts`,
//! `debugPrintLoopList`, both `false` upstream) are omitted.
//! A graph without `init()` yields an empty result here
//! (Java dereferences `heads`).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::block::block_subs_mut;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_list_new, cmd_take_items};
use crate::graph::graph::populate::populate_parts;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::loop_detector::LoopDetector;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::second_pass_exception::SecondPassException;
use crate::graph::throw_state::ThrowState;
use crate::helpers::reference::Reference;

impl Graph {
    /// Translates the graph (Java `translate`).
    #[allow(
        clippy::too_many_lines,
        reason = "Java translate pipeline kept sequential"
    )]
    pub fn translate(
        &mut self,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        static_operation: i32,
        path: Option<&str>,
    ) -> Result<Vec<Box<dyn GraphTargetItem>>, SecondPassException> {
        self.goto_target_ips.clear();
        let Some(heads) = self.heads.clone() else {
            return Ok(Vec::new());
        };
        let mut all_parts: Vec<GraphPartRef> = Vec::new();
        for head in &heads {
            populate_parts(head, &mut all_parts);
        }
        self.after_populate_all_parts(&all_parts);
        let mut stack = self.create_translate_stack(path);
        let mut throw_states = self.get_throw_states(local_data, &all_parts);
        self.before_get_loops(local_data, path, &all_parts, &mut throw_states);
        let code_size = self.code.as_ref().map_or(0, |code| code.size());
        let detector = LoopDetector::with_code_size(code_size);
        let mut loops: Vec<LoopRef> = Vec::new();
        let (switch_cases, switch_breaks, second_pass_present) = {
            let borrowed = local_data.borrow();
            match borrowed.second_pass_data() {
                Some(data) => (data.switch_cases.clone(), data.switch_breaks.clone(), true),
                None => (Vec::new(), Vec::new(), false),
            }
        };
        detector.detect_loops(
            &heads,
            &mut loops,
            &throw_states,
            &all_parts,
            &switch_cases,
            &switch_breaks,
            second_pass_present,
        );
        self.after_get_loops(local_data, path, &all_parts);
        self.do_not_process_ifs = !second_pass_present;

        // First pass print.
        let has_empty_stack_pops = Reference::new(false);
        let mut gotos: Vec<GotoItem> = Vec::new();
        let mut part_codes: Vec<(GraphPartRef, CmdList)> = Vec::new();
        let mut part_code_pos: Vec<(GraphPartRef, i32)> = Vec::new();
        let mut visited: Vec<GraphPartRef> = Vec::new();
        let ret_cell = cmd_list_new();
        {
            let mut cx = PrintCx {
                has_empty_stack_pops: &has_empty_stack_pops,
                found_gotos: &mut gotos,
                part_codes: &mut part_codes,
                part_code_pos: &mut part_code_pos,
                visited: &mut visited,
                local_data,
                all_parts: &all_parts,
                loops: &mut loops,
                throw_states: &mut throw_states,
                static_operation,
                path,
            };
            self.print_graph(
                &mut cx,
                &mut stack,
                None,
                heads.first().cloned(),
                None,
                None,
                Some(ret_cell.clone()),
                0,
            );
        }
        let mut ret = cmd_take_items(&ret_cell);

        if !second_pass_present {
            let prepared =
                self.prepare_second_pass(&*local_data.borrow(), &loops, &throw_states, &ret);
            if let Some(mut second_pass_data) = prepared {
                second_pass_data
                    .goto_target_ips
                    .extend(self.goto_target_ips.iter().copied());
                return Err(SecondPassException::with_first_pass_result(
                    second_pass_data,
                    Some(ret),
                ));
            }
        }

        Self::process_if_gotos2(&mut Vec::new(), &mut gotos, &mut ret);
        Self::process_if_gotos(&mut gotos, &mut ret);
        Self::process_script_end(&mut ret);

        // Single-use labels are un-named (Java mutates the
        // shared GotoItem objects; the port walks the tree).
        let mut label_counts: std::collections::HashMap<String, i32> =
            std::collections::HashMap::new();
        for goto in &gotos {
            if let Some(label) = &goto.label_name {
                *label_counts.entry(label.clone()).or_insert(0) += 1;
            }
        }
        let single_use: HashSet<String> = label_counts
            .into_iter()
            .filter_map(|(label, count)| (count == 1).then_some(label))
            .collect();
        if !single_use.is_empty() {
            null_single_use_labels(&mut ret, &single_use);
        }

        self.expand_gotos(&mut ret);
        let root_snapshot: Vec<Box<dyn GraphTargetItem>> =
            ret.iter().map(|item| item.clone_box()).collect();
        self.merge_duplicated_conditionals(&mut ret, &root_snapshot);
        // FLEX-282 step 5b: `processIfs` runs on the
        // IR at the conversion boundaries (the legacy
        // fn remains for building-phase callers).
        // FLEX-282 step 5a: `propagateBreaks` and
        // `makeAllCommands` (`stack.finishBlock`) run on
        // the IR at the conversion boundaries; the stack
        // snapshot below carries their inputs. The
        // `finalProcessStack` hook stays here (AS2
        // frame-loaded scope capture reads the legacy
        // list; the capture position moves before
        // `propagateBreaks`, under which the captured
        // direct-value string set is invariant).
        self.final_process_stack(&mut stack, &mut ret, path);
        // FLEX-282 step 4: resolvePopsAfterExitIfs and
        // promoteUnpoppedPushItems run on the IR at the
        // conversion boundaries (legacy pre-final
        // position preserved).
        let mut final_data =
            self.get_final_data(&*local_data.borrow(), loops.clone(), &throw_states);
        // FLEX-282: the IR final process at the
        // conversion boundary consumes this data.
        final_data.do_not_process_ifs = self.do_not_process_ifs;
        final_data.stack_snapshot = Some(stack.take_snapshot());
        self.captured_final_data = Some(final_data);
        // FLEX-282: `structureSharedConditionalTails` and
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

    /// Prepares second-pass data (Java `prepareSecondPass`;
    /// base always prepares one).
    pub fn base_prepare_second_pass(
        &self,
        local_data: &dyn BaseLocalData,
        _loops: &[LoopRef],
        _throw_states: &[ThrowState],
        _list: &[Box<dyn GraphTargetItem>],
    ) -> Option<SecondPassData> {
        let mut data = SecondPassData::new();
        data.switch_cases = local_data.switch_cases().to_vec();
        data.switch_breaks = local_data.switch_breaks().to_vec();
        Some(data)
    }

    /// Final-process data (Java `getFinalData` hook).
    pub fn base_get_final_data(
        &self,
        _local_data: &dyn BaseLocalData,
        loops: Vec<LoopRef>,
        _throw_states: &[ThrowState],
    ) -> FinalProcessLocalData {
        FinalProcessLocalData::new(loops)
    }

    /// After-populate hook (Java `afterPopulateAllParts`;
    /// base no-op).
    pub fn after_populate_all_parts(&self, _all_parts: &[GraphPartRef]) {}

    /// Throw states hook (Java `getThrowStates`; base empty).
    pub fn base_get_throw_states(
        &self,
        _local_data: &dyn BaseLocalData,
        _all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        Vec::new()
    }

    /// Before-loops hook (Java `beforeGetLoops`; base no-op).
    pub fn base_before_get_loops(
        &self,
        _local_data: &dyn BaseLocalData,
        _path: Option<&str>,
        _all_parts: &[GraphPartRef],
        _throw_states: &mut [ThrowState],
    ) {
    }

    /// After-loops hook (Java `afterGetLoops`; base no-op).
    pub fn base_after_get_loops(
        &self,
        _local_data: &dyn BaseLocalData,
        _path: Option<&str>,
        _all_parts: &[GraphPartRef],
    ) {
    }

    /// Whether a part is empty (Java `isPartEmpty` hook;
    /// base false).
    pub fn base_is_part_empty(&self, _part: &GraphPartRef) -> bool {
        false
    }

    /// Formats a list as `[a, b]` (Java `pathToString`).
    #[must_use]
    pub fn path_to_string<T: std::fmt::Display>(list: &[T]) -> String {
        let strs: Vec<String> = list.iter().map(std::string::ToString::to_string).collect();
        format!("[{}]", strs.join(", "))
    }

    /// Unique parts in order (Java `getUniquePartList`).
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

    /// Unique refs of a part whose edge is not a throw edge
    /// (Java `getUniqueRefsNoThrow`).
    #[must_use]
    pub fn get_unique_refs_no_throw(
        part: &GraphPartRef,
        throw_edges: &[crate::graph::graph_part_edge::GraphPartEdge],
    ) -> Vec<GraphPartRef> {
        let mut result: Vec<GraphPartRef> = Vec::new();
        for r in part.borrow().refs.clone() {
            let edge = crate::graph::graph_part_edge::GraphPartEdge::new(r.clone(), part.clone());
            if !throw_edges.iter().any(|known| known.edge_eq(&edge)) && !contains_part(&result, &r)
            {
                result.push(r);
            }
        }
        result
    }

    /// Computes loop back edges (Java `getBackEdges`).
    pub fn get_back_edges(
        &mut self,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        Self::clear_loops(loops);
        let Some(code) = self.code.clone() else {
            return;
        };
        for el in loops {
            el.borrow_mut().back_edges.clear();
            let Some(loop_continue) = el.borrow().loop_continue.clone() else {
                continue;
            };
            let unique_refs = Self::get_unique_part_list(&loop_continue.borrow().refs.clone());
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
                if leads_to(
                    local_data,
                    self,
                    code.as_ref(),
                    &loop_continue,
                    r,
                    loops,
                    throw_states,
                    false,
                ) {
                    el.borrow_mut().back_edges.push(r.clone());
                }
            }
            el.borrow_mut().phase = 1;
        }
        Self::clear_loops(loops);
    }
}

/// Un-names single-use goto labels in the tree (Java
/// mutates the shared goto objects recorded in `gotos`).
fn null_single_use_labels(list: &mut Vec<Box<dyn GraphTargetItem>>, single_use: &HashSet<String>) {
    for item in list.iter_mut() {
        if let Some(gi) = item.as_any_mut().downcast_mut::<GotoItem>()
            && gi
                .label_name
                .as_ref()
                .is_some_and(|label| single_use.contains(label))
        {
            gi.label_name = None;
        }
        if crate::graph::block::is_block_item(item.as_ref())
            && let Some(subs) = block_subs_mut(item)
        {
            for sub in subs {
                null_single_use_labels(sub, single_use);
            }
        }
    }
}
