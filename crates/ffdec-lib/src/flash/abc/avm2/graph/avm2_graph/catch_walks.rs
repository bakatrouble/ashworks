// SPDX-License-Identifier: LGPL-3.0-or-later
//! Catch-part walks split of `getThrowStates`:
//! `walkCatchPartsReg` + `walkCatchParts`.

use crate::flash::abc::avm2::code_stats::CodeStats;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPart, GraphPartRef, contains_part, part_eq};

use super::finally_switch_helpers::{
    get_local_register_id, is_get_local_ins, is_opcode, is_set_local_ins, set_local_register_id,
};
use super::throw_states::scope_pos_after;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::graph::graph::reachability_plumbing::invalidate_reachability_cache;
/// Java `walkCatchPartsReg`.
pub(super) fn walk_catch_parts_reg(
    code: &Avm2Code,
    register_id: i32,
    part: &GraphPartRef,
    start_ip: i32,
    catch_parts: &mut Vec<GraphPartRef>,
    path: &[GraphPartRef],
    visited: &mut Vec<GraphPartRef>,
) {
    if contains_part(visited, part) {
        return;
    }
    visited.push(part.clone());
    let mut new_path: Vec<GraphPartRef> = path.to_vec();
    new_path.push(part.clone());
    let end = part.borrow().end;
    for ip in start_ip..=end {
        let Some(ins) = code.code.get(usize::try_from(ip).unwrap_or(0)) else {
            continue;
        };
        if is_set_local_ins(ins) && set_local_register_id(ins) == Some(register_id) {
            return;
        }
        if is_opcode(ins, avm2_instructions::Kill) && ins.operands.first() == Some(&register_id) {
            return;
        }
        if is_get_local_ins(ins) && get_local_register_id(ins) == Some(register_id) {
            for path_part in &new_path {
                if !contains_part(catch_parts, path_part) {
                    catch_parts.push(path_part.clone());
                }
            }
        }
    }
    for next in part.borrow().next_parts.clone() {
        let next_start = next.borrow().start;
        walk_catch_parts_reg(
            code,
            register_id,
            &next,
            next_start,
            catch_parts,
            &new_path,
            visited,
        );
    }
}

/// Arguments for [`walk_catch_parts`].
pub(super) struct WalkCatchPartsArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub graph: &'a1 mut GraphContext,
    pub stats: &'a2 CodeStats,
    pub part: &'a3 GraphPartRef,
    pub start_ip: i32,
    pub catch_parts: &'a4 mut Vec<GraphPartRef>,
    pub scope_pos: i32,
    pub all_parts: &'a5 mut Vec<GraphPartRef>,
    pub is_finally: bool,
}

/// Java `walkCatchParts` (splits parts at scope drops).
pub(super) fn walk_catch_parts(args: WalkCatchPartsArgs<'_, '_, '_, '_, '_>) {
    let WalkCatchPartsArgs {
        graph,
        stats,
        part,
        start_ip,
        catch_parts,
        scope_pos,
        all_parts,
        is_finally,
    } = args;
    if contains_part(catch_parts, part) {
        return;
    }
    let end = part.borrow().end;
    let mut ip = start_ip;
    while ip <= end {
        if scope_pos_after(stats, usize::try_from(ip).unwrap_or(0)) < scope_pos {
            // popscope can be followed by jump (break/continue):
            // treat as single block when only kill/jump/debugline remain.
            let mut only_kill_jump = true;
            let mut j = ip + 1;
            while j <= end {
                let opcode = stats
                    .instruction_stats
                    .get(usize::try_from(j).unwrap_or(0))
                    .map(|entry| entry.ins.definition.code);
                if opcode == Some(avm2_instructions::Kill)
                    || opcode == Some(avm2_instructions::Jump)
                    || opcode == Some(avm2_instructions::DebugLine)
                {
                    j += 1;
                    continue;
                }
                only_kill_jump = false;
                break;
            }
            if only_kill_jump {
                catch_parts.push(part.clone());
                return;
            }
            if ip < end && !is_finally {
                // split part into half
                invalidate_reachability_cache(graph);
                let second_part = GraphPart::new(ip + 1, part.borrow().end);
                {
                    let mut borrowed = part.borrow_mut();
                    borrowed.end = ip;
                }
                let old_next_parts = part.borrow().next_parts.clone();
                for next in &old_next_parts {
                    let mut next_borrowed = next.borrow_mut();
                    if let Some(position) = next_borrowed
                        .refs
                        .iter()
                        .position(|reference| part_eq(reference, part))
                    {
                        next_borrowed.refs[position] = second_part.clone();
                    }
                }
                {
                    let mut second_borrowed = second_part.borrow_mut();
                    second_borrowed
                        .next_parts
                        .extend(old_next_parts.iter().cloned());
                    second_borrowed.closed_time = part.borrow().closed_time;
                    second_borrowed.level = part.borrow().level;
                    second_borrowed.path = part.borrow().path.clone();
                }
                {
                    let mut borrowed = part.borrow_mut();
                    borrowed.next_parts.clear();
                    borrowed.next_parts.push(second_part.clone());
                }
                second_part.borrow_mut().refs.push(part.clone());
                all_parts.push(second_part);
            }
            catch_parts.push(part.clone());
            return;
        }
        ip += 1;
    }
    catch_parts.push(part.clone());
    for next in part.borrow().next_parts.clone() {
        let next_start = next.borrow().start;
        walk_catch_parts(WalkCatchPartsArgs {
            graph,
            stats,
            part: &next,
            start_ip: next_start,
            catch_parts,
            scope_pos,
            all_parts,
            is_finally,
        });
    }
}
