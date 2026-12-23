// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.visitCode` (reachability refs),
//! `removeDeadCode`, `removeLabelsAndDebugLine` and
//! `inlineJumpExit`.
//!
//! Documented deviations:
//! - Java's `CancellableWorker.isInterrupted()`
//!   checks and FINE/SEVERE logs have no port
//!   equivalent and are skipped (failed `adr2pos`
//!   conversions are simply ignored, as upstream).
//! - `removeDeadCode`'s out-parameter is the port
//!   `Reference<i32>` cell Java uses; the one-arg
//!   form discards it exactly like upstream.
//! - `inlineJumpExit` clones the exit instruction's
//!   definition/operands into the replacement
//!   (Java shares the arrays; port clone stance).

use std::collections::{HashMap, VecDeque};

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::helpers::reference::Reference;

use super::Avm2Code;

impl Avm2Code {
    /// Java private `visitCode(ip, lastIp, refs)`
    /// walk (queue of position/predecessor pairs).
    fn visit_code_walk(
        &self,
        start_ip: i32,
        start_last_ip: i32,
        refs: &mut HashMap<i32, Vec<i32>>,
    ) {
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        let mut to_visit: VecDeque<i32> = VecDeque::new();
        let mut to_visit_last: VecDeque<i32> = VecDeque::new();
        to_visit.push_back(start_ip);
        to_visit_last.push_back(start_last_ip);
        while let Some(mut ip) = to_visit.pop_front() {
            let mut last_ip = to_visit_last.pop_front().unwrap_or(0);
            while ip < size {
                refs.entry(ip).or_default().push(last_ip);
                last_ip = ip;
                if refs[&ip].len() > 1 {
                    break;
                }
                let index = usize::try_from(ip).unwrap_or(0);
                let ins = &self.code[index];
                let ins_code = ins.definition.code;
                let if_type = ins.definition.if_type;
                let target_address = ins.get_target_address();
                let operands = ins.operands.clone();
                if matches!(
                    ins_code,
                    avm2_instructions::Throw
                        | avm2_instructions::ReturnValue
                        | avm2_instructions::ReturnVoid
                ) {
                    break;
                }
                if ins_code == avm2_instructions::LookupSwitch {
                    // Java enqueues case targets and
                    // jumps to the default inside one
                    // try: a failed conversion abandons
                    // the rest (already-enqueued targets
                    // stay queued) and falls through.
                    let mut failed = false;
                    for case_operand in operands.iter().skip(2) {
                        if let Ok(target_pos) =
                            self.adr2pos(self.pos2adr(ip) + i64::from(*case_operand))
                        {
                            to_visit.push_back(target_pos);
                            to_visit_last.push_back(ip);
                        } else {
                            failed = true;
                            break;
                        }
                    }
                    if !failed
                        && let Ok(default_pos) = self.adr2pos(
                            self.pos2adr(ip) + i64::from(operands.first().copied().unwrap_or(0)),
                        )
                    {
                        ip = default_pos;
                        continue;
                    }
                }
                if ins_code == avm2_instructions::Jump {
                    if let Ok(target_pos) = self.adr2pos(target_address) {
                        ip = target_pos;
                        continue;
                    }
                } else if if_type && let Ok(target_pos) = self.adr2pos(target_address) {
                    to_visit.push_back(target_pos);
                    to_visit_last.push_back(ip);
                }
                ip += 1;
            }
        }
    }

    /// Java `visitCode(MethodBody)`: per-position
    /// predecessor lists, seeded for every position
    /// and walked from 0 plus each exception target.
    #[must_use]
    pub fn compute_code_predecessors(&self, body: &MethodBody) -> HashMap<i32, Vec<i32>> {
        let mut refs: HashMap<i32, Vec<i32>> = HashMap::new();
        for i in 0..i32::try_from(self.code.len()).unwrap_or(i32::MAX) {
            refs.insert(i, Vec::new());
        }
        self.visit_code_walk(0, 0, &mut refs);
        for exception in &body.exceptions {
            if let Ok(target_pos) = self.adr2pos(i64::from(exception.target_offset)) {
                self.visit_code_walk(target_pos, -1, &mut refs);
            }
        }
        refs
    }

    /// Java `removeDeadCode(body)`.
    pub fn remove_dead_code(&mut self, body: &mut MethodBody) -> i32 {
        let min_changed_ip_ref = Reference::new(-1);
        self.remove_dead_code_ref(body, &min_changed_ip_ref)
    }

    /// Java `removeDeadCode(body, minChangedIpRef)`.
    pub fn remove_dead_code_ref(
        &mut self,
        body: &mut MethodBody,
        min_changed_ip_ref: &Reference<i32>,
    ) -> i32 {
        let refs = self.compute_code_predecessors(body);
        let mut cnt: i32 = 0;
        let mut min_changed_ip: i32 = -1;
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        for i in (0..size).rev() {
            if refs.get(&i).is_none_or(Vec::is_empty) {
                min_changed_ip = i;
                let index = usize::try_from(i).unwrap_or(0);
                self.code[index].set_ignored(true, 0);
                cnt += 1;
            }
        }
        self.remove_ignored(Some(body));

        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        for i in (0..size).rev() {
            let index = usize::try_from(i).unwrap_or(0);
            let ins = &self.code[index];
            let is_jump_zero = ins.definition.code == avm2_instructions::Jump
                && ins.operands.first().copied() == Some(0);
            let is_label_or_debug_line = matches!(
                ins.definition.code,
                avm2_instructions::Label | avm2_instructions::DebugLine
            );
            if is_jump_zero || is_label_or_debug_line {
                ins.set_ignored(true, 0);
                if min_changed_ip == -1 || min_changed_ip > i {
                    min_changed_ip = i;
                }
                cnt += 1;
            }
        }
        self.remove_ignored(Some(body));
        min_changed_ip_ref.set_val(min_changed_ip);
        cnt
    }

    /// Java `removeLabelsAndDebugLine`.
    pub fn remove_labels_and_debug_line(&mut self, body: Option<&mut MethodBody>) -> i32 {
        let mut cnt: i32 = 0;
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        for i in (0..size).rev() {
            let index = usize::try_from(i).unwrap_or(0);
            let ins = &self.code[index];
            if matches!(
                ins.definition.code,
                avm2_instructions::Label | avm2_instructions::DebugLine
            ) {
                ins.set_ignored(true, 0);
                cnt += 1;
            }
        }
        self.remove_ignored(body);
        cnt
    }

    /// Java `inlineJumpExit`.
    pub fn inline_jump_exit(&mut self) -> bool {
        let mut modified = false;
        let csize = self.code.len();
        for i in 0..csize {
            let ins_len = self.code[i].get_bytes_length();
            let pos = i32::try_from(i).unwrap_or(i32::MAX);
            let ofs = self.pos2adr(pos);
            if self.code[i].definition.code == avm2_instructions::Jump {
                let target_ofs = ofs
                    + i64::from(ins_len)
                    + i64::from(self.code[i].operands.first().copied().unwrap_or(0));
                if let Ok(ni) = self.adr2pos(target_ofs)
                    && ni > -1
                    && let Some(ins2) = usize::try_from(ni)
                        .ok()
                        .and_then(|index| self.code.get(index))
                    && ins2.is_exit()
                {
                    let replacement =
                        Avm2Instruction::new(ofs, ins2.definition.clone(), ins2.operands.clone());
                    self.code[i] = replacement;
                    modified = true;
                }
            }
        }
        modified
    }
}
