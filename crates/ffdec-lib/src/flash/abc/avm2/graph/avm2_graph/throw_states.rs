// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getThrowStates` family split of `AVM2Graph`:
//! catch-part walks, `getCatchedExceptionIds`,
//! `searchFirstPartOutSideTryCatch`. Out-of-range
//! accesses Java would throw on are guarded.

use crate::flash::abc::avm2::graph::avm2_graph::catch_walks::WalkCatchPartsArgs;
use ash_abc_core::structured::{Exception, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::code_stats::CodeStats;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::throw_state::ThrowState;

use super::Avm2Graph;
use super::finally_switch_helpers::{is_get_local_ins, is_opcode, set_local_register_id};
use crate::graph::graph::make_graph::search_part;

/// Whether an exception is a catch-all (Java
/// `isCatchAll`): finally-shaped exception whose
/// detected kind stayed unknown.
pub(super) fn is_catch_all(local_data: &Avm2LocalData, exceptions: &[Exception], e: i32) -> bool {
    let index = usize::try_from(e).unwrap_or(usize::MAX);
    exceptions
        .get(index)
        .is_some_and(|exception| exception.variable_name == 0 && exception.type_name == 0)
        && local_data.finally_kinds.get(&e) == Some(&super::FINALLY_KIND_UNKNOWN)
}

/// End of the compiler catch-scope setup (Java
/// `getCatchScopeSetupEnd`).
fn get_catch_scope_setup_end(
    code: &Avm2Code,
    exceptions: &[Exception],
    exception_index: i32,
) -> i32 {
    let index = usize::try_from(exception_index).unwrap_or(usize::MAX);
    let Some(exception) = exceptions.get(index) else {
        return -1;
    };
    let Ok(target_ip) = code.adr2pos(i64::from(exception.target_offset)) else {
        return -1;
    };
    let mut ip = target_ip;
    while ip < i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
        let Some(ins) = code.code.get(usize::try_from(ip).unwrap_or(0)) else {
            break;
        };
        if ins.definition.code == avm2_instructions::NewCatch {
            return if ins.operands.first() == Some(&exception_index) {
                ip + 1
            } else {
                target_ip
            };
        }
        if !(is_get_local_ins(ins)
            || is_opcode(ins, avm2_instructions::PushScope)
            || is_opcode(ins, avm2_instructions::DebugLine)
            || is_opcode(ins, avm2_instructions::Nop)
            || is_opcode(ins, avm2_instructions::Label))
        {
            return target_ip;
        }
        ip += 1;
    }
    target_ip
}

/// `scopepos_after` from stats (0 when out of range).
pub(super) fn scope_pos_after(stats: &CodeStats, ip: usize) -> i32 {
    stats
        .instruction_stats
        .get(ip)
        .map_or(0, |entry| entry.scope_pos_after)
}

impl Avm2Graph {
    /// Java `getThrowStates`.
    pub(super) fn get_throw_states_impl(
        &self,
        graph: &mut GraphContext,
        local_data: &mut Avm2LocalData,
        all_parts: &[GraphPartRef],
    ) -> Vec<ThrowState> {
        if self.body.is_none() {
            return Vec::new();
        }
        self.throw_states_stats(local_data);

        let Some(body) = self.body.as_ref() else {
            return Vec::new();
        };
        let mut ret: Vec<ThrowState> = Vec::new();
        for (index, exception) in body.exceptions.iter().enumerate() {
            ret.push(self.get_throw_one(graph, local_data, all_parts, body, index, exception));
        }
        ret
    }

    /// Code-stats setup of [`Self::get_throw_states_impl`].
    fn throw_states_stats(&self, local_data: &mut Avm2LocalData) {
        let code_cell = self.code.borrow();
        if let Some(method_body) = local_data.method_body.clone().or_else(|| self.body.clone()) {
            let abc_ref = local_data.abc.as_deref().unwrap_or_else(|| &*self.abc);
            let stats = code_cell.get_stats(
                abc_ref,
                &method_body,
                i32::try_from(method_body.init_scope_depth).unwrap_or(0),
                false,
            );
            local_data.code_stats =
                stats.map(|stats| std::rc::Rc::new(std::cell::RefCell::new(stats)));
        }
        drop(code_cell);
    }

    /// Per-exception state of [`Self::get_throw_states_impl`].
    fn get_throw_one(
        &self,
        graph: &mut GraphContext,
        local_data: &mut Avm2LocalData,
        all_parts: &[GraphPartRef],
        body: &MethodBody,
        index: usize,
        exception: &Exception,
    ) -> ThrowState {
        let e = i32::try_from(index).unwrap_or(i32::MAX);
        let mut throw_state = ThrowState::new(e);
        let (target_ip_v, start_ip, end_ip) = {
            let code = self.code.borrow();
            let target = code
                .adr2pos(i64::from(exception.target_offset))
                .unwrap_or(-1);
            let start = code
                .adr2pos_nearest(i64::from(exception.from_offset), true)
                .unwrap_or(-1);
            let end = code
                .adr2pos_nearest(i64::from(exception.to_offset), true)
                .unwrap_or(-1);
            (target, start, end)
        };
        throw_state.target_part = search_part(graph, target_ip_v, all_parts);
        throw_state.start_part = search_part(graph, start_ip, all_parts);
        let catch_setup_end = get_catch_scope_setup_end(&self.code.borrow(), &body.exceptions, e);
        for part in all_parts {
            let (p_start, p_end) = {
                let borrowed = part.borrow();
                (borrowed.start, borrowed.end)
            };
            if p_start >= start_ip && p_start < end_ip {
                // Some protected ranges extend into their own
                // handler's scope setup. This compiler prefix
                // is not a re-entry into the catch body and
                // must not create an exception loop.
                if p_start >= target_ip_v && i32::min(p_end + 1, end_ip) <= catch_setup_end {
                    continue;
                }
                throw_state.throwing_parts.push(part.clone());
            }
        }

        let (part, scope_pos, ip) =
            self.throw_states_scan_scope(local_data, throw_state.target_part.as_ref());
        throw_state.catch_parts = self.throw_states_catch_parts(ThrowCatchArgs {
            graph: &mut *graph,
            local_data,
            all_parts,
            exception,
            target_part: &throw_state.target_part,
            part: &part,
            scope_pos,
            ip,
        });
        throw_state
    }

    /// Scope scan of [`Self::get_throw_one`].
    fn throw_states_scan_scope(
        &self,
        local_data: &Avm2LocalData,
        target_part: Option<&GraphPartRef>,
    ) -> (Option<GraphPartRef>, i32, i32) {
        let mut part = target_part.cloned();
        let mut scope_pos: i32 = -1;
        let mut ip: i32 = 0;
        if let Some(start_part) = &part {
            // Java: scan from target part start, following
            // single-ref chains at part ends.
            let mut current = start_part.clone();
            let mut was_new_catch = false;
            let mut chain_visited: Vec<GraphPartRef> = vec![current.clone()];
            ip = current.borrow().start;
            'scan: loop {
                let c_end = current.borrow().end;
                if ip > c_end {
                    break;
                }
                let ins_opcode = {
                    let code = self.code.borrow();
                    code.code
                        .get(usize::try_from(ip).unwrap_or(0))
                        .map(|ins| ins.definition.code)
                };
                if ins_opcode == Some(avm2_instructions::NewCatch) {
                    was_new_catch = true;
                }
                if ins_opcode == Some(avm2_instructions::PushScope) && was_new_catch {
                    if let Some(stats) = &local_data.code_stats {
                        scope_pos =
                            scope_pos_after(&stats.borrow(), usize::try_from(ip).unwrap_or(0));
                    }
                    break 'scan;
                }
                let next_parts = current.borrow().next_parts.clone();
                if ip == c_end && next_parts.len() == 1 && next_parts[0].borrow().refs.len() == 1 {
                    let next_part = next_parts[0].clone();
                    if contains_part(&chain_visited, &next_part) {
                        // Java would loop forever on a cycle; guard.
                        break 'scan;
                    }
                    chain_visited.push(next_part.clone());
                    current = next_part;
                    ip = current.borrow().start;
                    continue 'scan;
                }
                ip += 1;
            }
            part = Some(current);
        }
        (part, scope_pos, ip)
    }

    /// Catch-parts computation of [`Self::get_throw_one`].
    fn throw_states_catch_parts(
        &self,
        args: ThrowCatchArgs<'_, '_, '_, '_, '_>,
    ) -> Vec<GraphPartRef> {
        let ThrowCatchArgs {
            graph,
            local_data,
            all_parts,
            exception,
            target_part,
            part,
            scope_pos,
            ip,
        } = args;
        let mut ip = ip;
        let mut part = part.clone();
        let mut catch_parts: Vec<GraphPartRef> = Vec::new();
        if scope_pos > -1 {
            if let (Some(part_ref), Some(stats)) = (&part, &local_data.code_stats) {
                let mut all_parts_mut: Vec<GraphPartRef> = all_parts.to_vec();
                let stats_borrowed = stats.borrow();
                super::catch_walks::walk_catch_parts(WalkCatchPartsArgs {
                    graph,
                    stats: &stats_borrowed,
                    part: part_ref,
                    start_ip: ip,
                    catch_parts: &mut catch_parts,
                    scope_pos,
                    all_parts: &mut all_parts_mut,
                    is_finally: exception.variable_name == 0 && exception.type_name == 0,
                });
            }
        } else {
            // No newcatch..pushscope found in catch,
            // probably swftools.
            if let Some(start_part) = target_part.clone() {
                ip = start_part.borrow().start;
                let mut local_reg_id: i32 = -1;
                let mut current = start_part.clone();
                let mut chain_visited2: Vec<GraphPartRef> = vec![current.clone()];
                'scan2: loop {
                    let c_end = current.borrow().end;
                    if ip > c_end {
                        break;
                    }
                    let (is_ignorable, set_local_reg) = {
                        let code = self.code.borrow();
                        match code.code.get(usize::try_from(ip).unwrap_or(0)) {
                            Some(ins) => (
                                is_opcode(ins, avm2_instructions::Nop)
                                    || is_opcode(ins, avm2_instructions::DebugLine)
                                    || is_opcode(ins, avm2_instructions::Jump),
                                set_local_register_id(ins),
                            ),
                            None => (false, None),
                        }
                    };
                    if is_ignorable {
                        // ignore
                    } else if let Some(reg) = set_local_reg {
                        local_reg_id = reg;
                        break 'scan2;
                    } else {
                        break 'scan2;
                    }
                    let next_parts = current.borrow().next_parts.clone();
                    if ip == c_end
                        && next_parts.len() == 1
                        && next_parts[0].borrow().refs.len() == 1
                    {
                        let next_part = next_parts[0].clone();
                        if contains_part(&chain_visited2, &next_part) {
                            break 'scan2;
                        }
                        chain_visited2.push(next_part.clone());
                        current = next_part;
                        ip = current.borrow().start;
                        continue 'scan2;
                    }
                    ip += 1;
                }
                part = Some(current);
                if local_reg_id != -1
                    && let Some(part_ref) = &part
                {
                    let mut visited: Vec<GraphPartRef> = Vec::new();
                    super::catch_walks::walk_catch_parts_reg(
                        &self.code.borrow(),
                        local_reg_id,
                        part_ref,
                        ip + 1,
                        &mut catch_parts,
                        &[],
                        &mut visited,
                    );
                }
            }
        }
        catch_parts
    }
}

/// Arguments for [`Avm2Graph::throw_states_catch_parts`].
struct ThrowCatchArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    graph: &'a1 mut GraphContext,
    local_data: &'a2 mut Avm2LocalData,
    all_parts: &'a3 [GraphPartRef],
    exception: &'a4 Exception,
    target_part: &'a5 Option<GraphPartRef>,
    part: &'a5 Option<GraphPartRef>,
    scope_pos: i32,
    ip: i32,
}
