// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getStats` / `walkCode` / `getMaxLocal` split of
//! `AVM2Code.java` (Java lines 3723-3945). Stack and
//! scope deltas delegate to the ported `InsBehavior`
//! hooks (Java `getStackDelta` /
//! `getScopeStackDelta` defaults read the definition
//! table). The `NewFunctionIns` `autoFill` branch is
//! skipped: `autoFillStats` has no port yet and the
//! ported `getThrowStates` caller passes `false`
//! upstream as well (documented).

use std::collections::VecDeque;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::code_stats::CodeStats;
use crate::flash::abc::avm2::graph::finally_switch_search::{
    get_local_register_id, is_set_local_ins, set_local_register_id,
};
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;

use super::Avm2Code;

/// Dialect-side code statistics on [`Avm2Code`].
pub trait Avm2CodeStatsExt {
    /// Walks code filling stats (Java `walkCode`).
    fn walk_code(
        &self,
        stats: &mut CodeStats,
        start_pos: i32,
        start_stack: i32,
        start_scope: i32,
        abc: &Abc,
    ) -> bool;

    /// One queued window of `walk_code`.
    fn walk_window(
        &self,
        stats: &mut CodeStats,
        abc: &Abc,
        queue: &mut VecDeque<WalkCodeWindow>,
        code_len: i32,
        window: WalkCodeWindow,
    ) -> bool;

    /// Queues switch jump targets (Java `walkCode` arm).
    fn queue_switch_targets(
        &self,
        ins: &Avm2Instruction,
        pos: i32,
        stack: i32,
        scope: i32,
        queue: &mut VecDeque<WalkCodeWindow>,
    ) -> bool;

    /// Gets code stats (Java `getStats`); `None` when
    /// a walk fails (Java `null`).
    fn get_stats(
        &self,
        abc: &Abc,
        body: &MethodBody,
        init_scope: i32,
        auto_fill: bool,
    ) -> Option<CodeStats>;

    /// Max local register stats (Java `getMaxLocal`).
    fn get_max_local(&self) -> CodeStats;
}

/// Stack delta of an instruction (Java
/// `definition.getStackDelta(ins, abc)`).
pub(crate) fn ins_stack_delta(ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
    match behavior_for(ins.definition.code) {
        Some(behavior) => behavior.stack_push_count(ins, abc) - behavior.stack_pop_count(ins, abc),
        None => ins.definition.stack_delta(),
    }
}

/// Scope stack delta (Java
/// `definition.getScopeStackDelta(ins, abc)`).
fn ins_scope_delta(ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
    match behavior_for(ins.definition.code) {
        Some(behavior) => behavior.scope_stack_delta(ins, abc),
        None => 0,
    }
}

fn handle_register(stats: &mut CodeStats, reg: i32) {
    if reg + 1 > stats.max_local {
        stats.max_local = reg + 1;
    }
}

/// Registers touched by an instruction (Java
/// `handleRegister` dispatch in `walkCode` /
/// `getMaxLocal`).
fn register_ids(ins: &Avm2Instruction) -> Vec<i32> {
    if let Some(reg) = set_local_register_id(ins) {
        return vec![reg];
    }
    if let Some(reg) = get_local_register_id(ins) {
        return vec![reg];
    }
    let mut regs = Vec::new();
    for (i, operand_type) in ins.definition.operands.iter().enumerate() {
        if *operand_type == DAT_LOCAL_REG_INDEX
            && let Some(operand) = ins.operands.get(i)
        {
            regs.push(*operand);
        }
    }
    regs
}

#[derive(Clone, Copy)]
pub struct WalkCodeWindow {
    pos: i32,
    stack: i32,
    scope: i32,
}

impl Avm2CodeStatsExt for Avm2Code {
    /// Walks code filling stats (Java `walkCode`).
    /// Returns `false` when a jump target is invalid
    /// (Java `ConvertException` → false).
    fn walk_code(
        &self,
        stats: &mut CodeStats,
        start_pos: i32,
        start_stack: i32,
        start_scope: i32,
        abc: &Abc,
    ) -> bool {
        let mut queue: VecDeque<WalkCodeWindow> = VecDeque::new();
        queue.push_back(WalkCodeWindow {
            pos: start_pos,
            stack: start_stack,
            scope: start_scope,
        });
        let code_len = i32::try_from(self.code.len()).unwrap_or(i32::MAX);

        while let Some(window) = queue.pop_front() {
            if !self.walk_window(stats, abc, &mut queue, code_len, window) {
                return false;
            }
        }
        true
    }

    /// One queued window of [`Self::walk_code`]: walks
    /// straight-line code until a terminator, a seen
    /// instruction, or the end of the code.
    fn walk_window(
        &self,
        stats: &mut CodeStats,
        abc: &Abc,
        queue: &mut VecDeque<WalkCodeWindow>,
        code_len: i32,
        window: WalkCodeWindow,
    ) -> bool {
        let mut pos = window.pos;
        let mut stack = window.stack;
        let mut scope = window.scope;
        while pos < code_len {
            let Some(ins) = self.code.get(usize::try_from(pos).unwrap_or(0)) else {
                return true;
            };
            if stats
                .instruction_stats
                .get(usize::try_from(pos).unwrap_or(0))
                .is_some_and(|entry| entry.seen)
            {
                return true;
            }
            // NewFunctionIns autoFill branch: skipped
            // (see module doc).
            {
                let entry = &mut stats.instruction_stats[usize::try_from(pos).unwrap_or(0)];
                entry.seen = true;
                entry.stack_pos = stack;
                entry.scope_pos = scope;
            }
            let stack_delta = ins_stack_delta(ins, Some(abc));
            let scope_delta = ins_scope_delta(ins, Some(abc));
            stack += stack_delta;
            scope += scope_delta;
            {
                let entry = &mut stats.instruction_stats[usize::try_from(pos).unwrap_or(0)];
                entry.stack_pos_after = stack;
                entry.scope_pos_after = scope;
            }
            if stack > stats.max_stack {
                stats.max_stack = stack;
            }
            if scope > stats.max_scope {
                stats.max_scope = scope;
            }
            if ins.definition.code == avm2_instructions::DXNS
                || ins.definition.code == avm2_instructions::DXNSLate
            {
                stats.has_set_dxns = true;
            }
            if ins.definition.code == avm2_instructions::NewActivation {
                stats.has_activation = true;
            }
            for reg in register_ids(ins) {
                handle_register(stats, reg);
            }
            let code_op = ins.definition.code;
            if code_op == avm2_instructions::ReturnValue
                || code_op == avm2_instructions::ReturnVoid
                || code_op == avm2_instructions::Throw
            {
                return true;
            }
            if code_op == avm2_instructions::Jump {
                match self.adr2pos(ins.get_target_address()) {
                    Ok(new_pos) => {
                        pos = new_pos;
                        continue;
                    }
                    Err(_) => return false,
                }
            } else if ins.definition.if_type {
                match self.adr2pos(ins.get_target_address()) {
                    Ok(new_pos) => {
                        queue.push_back(WalkCodeWindow {
                            pos: new_pos,
                            stack,
                            scope,
                        });
                    }
                    Err(_) => return false,
                }
            }
            if code_op == avm2_instructions::LookupSwitch
                && !self.queue_switch_targets(ins, pos, stack, scope, queue)
            {
                return false;
            }
            pos += 1;
        }
        true
    }

    /// LookupSwitch branch of [`Self::walk_window`]:
    /// queues every case target except operand 1.
    fn queue_switch_targets(
        &self,
        ins: &Avm2Instruction,
        pos: i32,
        stack: i32,
        scope: i32,
        queue: &mut VecDeque<WalkCodeWindow>,
    ) -> bool {
        for (i, operand) in ins.operands.iter().enumerate() {
            if i == 1 {
                continue;
            }
            let target_addr = self.pos2adr(pos) + i64::from(*operand);
            match self.adr2pos(target_addr) {
                Ok(new_pos) => {
                    queue.push_back(WalkCodeWindow {
                        pos: new_pos,
                        stack,
                        scope,
                    });
                }
                Err(_) => return false,
            }
        }
        true
    }

    /// Gets code stats (Java `getStats`); `None`
    /// when a walk fails (Java `null`).
    fn get_stats(
        &self,
        abc: &Abc,
        body: &MethodBody,
        init_scope: i32,
        _auto_fill: bool,
    ) -> Option<CodeStats> {
        let mut stats = CodeStats::from_code(self);
        stats.init_scope = init_scope;
        if !self.walk_code(&mut stats, 0, 0, init_scope, abc) {
            return None;
        }
        let mut scope_pos: i32 = -1;
        for exception in &body.exceptions {
            // Java wraps the per-exception body in a
            // ConvertException catch (ignore); the
            // walkCode false case returns null instead.
            let Ok(end_pos) = self.adr2pos(i64::from(exception.to_offset)) else {
                continue;
            };
            if scope_pos == -1 {
                let Some(entry) = stats
                    .instruction_stats
                    .get(usize::try_from(end_pos - 1).unwrap_or(0))
                else {
                    continue;
                };
                scope_pos = entry.scope_pos_after;
            }
            let visited: Vec<usize> = stats
                .instruction_stats
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.seen)
                .map(|(index, _)| index)
                .collect();
            let Ok(target_pos) = self.adr2pos(i64::from(exception.target_offset)) else {
                continue;
            };
            if !self.walk_code(&mut stats, target_pos, 1, scope_pos, abc) {
                return None;
            }
            let mut max_ip: usize = 0;
            for (index, entry) in stats.instruction_stats.iter().enumerate() {
                if entry.seen && !visited.contains(&index) {
                    max_ip = index;
                }
            }
            scope_pos = stats
                .instruction_stats
                .get(max_ip)
                .map_or(scope_pos, |entry| entry.scope_pos_after);
        }
        Some(stats)
    }

    /// Calculates maxlocal (Java `getMaxLocal`).
    fn get_max_local(&self) -> CodeStats {
        let mut stats = CodeStats::new();
        for ins in &self.code {
            let _ = is_set_local_ins(ins);
            for reg in register_ids(ins) {
                handle_register(&mut stats, reg);
            }
        }
        stats
    }
}
