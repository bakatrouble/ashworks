// SPDX-License-Identifier: LGPL-3.0-or-later
//! Catched-exception helpers split of `AVM2Graph`:
//! `searchFirstPartOutSideTryCatch`,
//! `nearestNonEmptyPart`, `getCatchedExceptionIds`,
//! `findNearestPartOutsideCatch`.

use ash_abc_core::structured::{Exception, MethodBody};

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::loop_::LoopRef;

use super::Avm2Graph;
use super::throw_states::is_catch_all;
use crate::graph::graph::hooks::is_part_empty;
use crate::graph::graph::make_graph::search_part;
use crate::graph::graph::reachability::get_reachable_parts;

/// Arguments for [`Avm2Graph::finally_index_for`].
struct FinallySearchArgs<'a1, 'a2, 'a3, 'a4> {
    graph: &'a1 mut GraphContext,
    local_data: &'a2 Avm2LocalData,
    body: &'a3 MethodBody,
    loops: &'a4 [LoopRef],
    all_parts: &'a4 [GraphPartRef],
    catched_exception_ids: &'a4 [i32],
    out_side_exception_part: Option<&'a4 GraphPartRef>,
    finallys_indices_to_be: &'a4 [i32],
}

impl Avm2Graph {
    /// Java `searchFirstPartOutSideTryCatch`.
    pub(super) fn search_first_part_outside_try_catch(
        &self,
        graph: &mut GraphContext,
        local_data: &Avm2LocalData,
        exception: &Exception,
        loops: &[LoopRef],
        all_parts: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        let (start_ip, end_ip) = {
            let code = self.code.borrow();
            (
                code.adr2pos_nearest(i64::from(exception.from_offset), true)
                    .unwrap_or(-1),
                code.adr2pos_nearest(i64::from(exception.to_offset), true)
                    .unwrap_or(-1),
            )
        };
        let start_part = search_part(graph, start_ip, all_parts)?;
        let mut sub_local_data = Avm2LocalData::from_other(local_data);
        sub_local_data.default_parts.clear();
        sub_local_data.default_ways.clear();
        sub_local_data.finally_index_to_default_graph_part.clear();
        sub_local_data.finally_indices_with_double_push.clear();
        sub_local_data.finally_jumps.clear();
        sub_local_data.finally_jumps_to_finally_index.clear();
        sub_local_data.finally_throw_parts.clear();
        sub_local_data.ignored_switches.clear();
        let mut reachable: Vec<GraphPartRef> = Vec::new();
        get_reachable_parts(
            graph,
            &sub_local_data,
            &start_part,
            &mut reachable,
            loops,
            &[],
        );
        for part in &reachable {
            let start = part.borrow().start;
            if start < start_ip || start >= end_ip {
                return Some(part.clone());
            }
        }
        None
    }

    /// Java `nearestNonEmptyPart`.
    #[expect(
        clippy::unused_self,
        reason = "trait method shape requires &self; state rides on the Graph parameter"
    )]
    pub(super) fn nearest_non_empty_part(
        &self,
        graph: &GraphContext,
        part: &GraphPartRef,
    ) -> GraphPartRef {
        let mut current = part.clone();
        while is_part_empty(graph, &current) {
            let next = current.borrow().next_parts.first().cloned();
            match next {
                Some(next_part) => current = next_part,
                // Java would throw; guard.
                None => break,
            }
        }
        current
    }

    /// Java `getCatchedExceptionIds`. Returns the
    /// catched exception ids and the finally index
    /// (-1 when none).
    pub(super) fn get_catched_exception_ids(
        &self,
        graph: &mut GraphContext,
        part: &GraphPartRef,
        previously_catched: &[i32],
        loops: &[LoopRef],
        local_data: &Avm2LocalData,
        all_parts: &[GraphPartRef],
    ) -> (Vec<i32>, i32) {
        let Some(body) = &self.body else {
            return (Vec::new(), -1);
        };
        let addr = {
            let code = self.code.borrow();
            code.pos2adr(part.borrow().start)
        };
        let (mut catched_exception_ids, mut finallys_indices_to_be) =
            self.scan_catching_exceptions(body, addr, previously_catched, local_data);
        finallys_indices_to_be.sort_by_key(|f| {
            std::cmp::Reverse(body.exceptions[usize::try_from(*f).unwrap_or(0)].to_offset)
        });
        let out_side_exception_part = if catched_exception_ids.is_empty() {
            None
        } else {
            let first = &body.exceptions[usize::try_from(catched_exception_ids[0]).unwrap_or(0)];
            self.search_first_part_outside_try_catch(graph, local_data, first, loops, all_parts)
        };
        self.pick_max_finally(body, &mut finallys_indices_to_be);
        let mut finally_index = self.finally_index_for(FinallySearchArgs {
            graph,
            local_data,
            body,
            loops,
            all_parts,
            catched_exception_ids: &catched_exception_ids,
            out_side_exception_part: out_side_exception_part.as_ref(),
            finallys_indices_to_be: &finallys_indices_to_be,
        });
        if finally_index == -1 && !finallys_indices_to_be.is_empty() {
            catched_exception_ids.clear();
            finally_index = finallys_indices_to_be[0];
        }
        (catched_exception_ids, finally_index)
    }

    /// Scans exceptions starting at `addr` for catched
    /// ids and pending finally indices.
    fn scan_catching_exceptions(
        &self,
        body: &MethodBody,
        addr: i64,
        previously_catched: &[i32],
        local_data: &Avm2LocalData,
    ) -> (Vec<i32>, Vec<i32>) {
        let mut catched_exception_ids: Vec<i32> = Vec::new();
        let mut finallys_indices_to_be: Vec<i32> = Vec::new();
        let mut max_end_addr: i64 = -1;
        for (index, exception) in body.exceptions.iter().enumerate() {
            let e = i32::try_from(index).unwrap_or(i32::MAX);
            let (fixed_start, fixed_end) = {
                let code = self.code.borrow();
                let start_pos = code
                    .adr2pos_nearest(i64::from(exception.from_offset), true)
                    .unwrap_or(-1);
                let end_pos = code
                    .adr2pos_nearest(i64::from(exception.to_offset), true)
                    .unwrap_or(-1);
                (code.pos2adr(start_pos), code.pos2adr(end_pos))
            };
            if previously_catched.contains(&e) {
                continue;
            }
            if addr == fixed_start {
                let is_finally = exception.variable_name == 0 && exception.type_name == 0;
                if is_finally && !is_catch_all(local_data, &body.exceptions, e) {
                    if fixed_end >= max_end_addr {
                        finallys_indices_to_be.push(e);
                    }
                } else {
                    let end_addr = fixed_end;
                    if end_addr > max_end_addr {
                        catched_exception_ids.clear();
                        max_end_addr = fixed_end;
                        catched_exception_ids.push(e);
                        // filter finallys that have lower endAddr
                        let mut k = 0;
                        while k < finallys_indices_to_be.len() {
                            let finally_exception = &body.exceptions
                                [usize::try_from(finallys_indices_to_be[k]).unwrap_or(0)];
                            if i64::from(finally_exception.to_offset) < end_addr {
                                finallys_indices_to_be.remove(k);
                            } else {
                                k += 1;
                            }
                        }
                    } else if end_addr == max_end_addr {
                        catched_exception_ids.push(e);
                    }
                }
            }
        }

        (catched_exception_ids, finallys_indices_to_be)
    }

    /// Keeps only the finally with the max fixed end.
    fn pick_max_finally(&self, body: &MethodBody, finallys_indices_to_be: &mut Vec<i32>) {
        if !finallys_indices_to_be.is_empty() {
            let mut max_end: i64 = 0;
            let mut max_f: i32 = -1;
            for f in finallys_indices_to_be.iter() {
                let fixed_end = {
                    let exception = &body.exceptions[usize::try_from(*f).unwrap_or(0)];
                    let code = self.code.borrow();
                    let end_pos = code
                        .adr2pos_nearest(i64::from(exception.to_offset), true)
                        .unwrap_or(-1);
                    code.pos2adr(end_pos)
                };
                if fixed_end > max_end {
                    max_end = fixed_end;
                    max_f = *f;
                }
            }
            finallys_indices_to_be.clear();
            finallys_indices_to_be.push(max_f);
        }
    }

    /// Whether the part span holds only push-byte/jump/nop
    /// instructions (upstream bug preserved: Java reads the
    /// instruction at `start` on every iteration).
    fn part_has_push_byte_only(&self, part: &GraphPartRef) -> bool {
        let (start, end) = {
            let borrowed = part.borrow();
            (borrowed.start, borrowed.end)
        };
        let mut has_push_byte_only = true;
        let mut ip = start;
        while ip <= end {
            // Upstream bug preserved: Java reads the
            // instruction at `start` on every iteration.
            let opcode = {
                let code = self.code.borrow();
                code.code
                    .get(usize::try_from(start).unwrap_or(0))
                    .map(|ins| ins.definition.code)
            };
            if opcode == Some(avm2_instructions::PushByte)
                || opcode == Some(avm2_instructions::Jump)
                || opcode == Some(avm2_instructions::Nop)
            {
                // empty
            } else {
                has_push_byte_only = false;
            }
            ip += 1;
        }
        has_push_byte_only
    }

    /// Finally index whose outside-catch part matches the
    /// out-side part (or the push-byte-only span).
    fn finally_index_for(&self, args: FinallySearchArgs<'_, '_, '_, '_>) -> i32 {
        let FinallySearchArgs {
            graph,
            local_data,
            body,
            loops,
            all_parts,
            catched_exception_ids,
            out_side_exception_part,
            finallys_indices_to_be,
        } = args;
        let mut finally_index: i32 = -1;
        for e in finallys_indices_to_be {
            let finally_exception = &body.exceptions[usize::try_from(*e).unwrap_or(0)];
            if catched_exception_ids.is_empty() || out_side_exception_part.is_none() {
                // there's no exception, finally only
                break;
            }
            let Some(out_side_part) = out_side_exception_part else {
                break;
            };
            let out_side_non_empty = self.nearest_non_empty_part(graph, out_side_part);
            let out_side_finally_part = self.search_first_part_outside_try_catch(
                graph,
                local_data,
                finally_exception,
                loops,
                all_parts,
            );
            if let Some(out_finally) = &out_side_finally_part
                && part_eq(&out_side_non_empty, out_finally)
            {
                finally_index = *e;
                break;
            }
            let next_parts = out_side_non_empty.borrow().next_parts.clone();
            if next_parts.len() == 1
                && out_side_finally_part
                    .as_ref()
                    .is_some_and(|part| part_eq(&next_parts[0], part))
                && self.part_has_push_byte_only(&out_side_non_empty)
            {
                finally_index = *e;
                break;
            }
        }
        finally_index
    }
}

/// Java `findNearestPartOutsideCatch`.
#[must_use]
pub(super) fn find_nearest_part_outside_catch(
    _try_target: &GraphPartRef,
    catch_parts: &[GraphPartRef],
) -> Option<GraphPartRef> {
    for part in catch_parts {
        for next in part.borrow().next_parts.clone() {
            if !contains_part(catch_parts, &next) {
                return Some(next);
            }
        }
    }
    None
}
