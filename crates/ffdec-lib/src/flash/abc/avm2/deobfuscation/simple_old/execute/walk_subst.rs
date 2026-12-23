// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dup/pop/substitution phases of the
//! simple-old execution walk (split of `walk.rs`
//! for the layout limit).

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::{alloc_current, must_with_item};
use crate::graph::unit_arena::{must_rc, must_source_rc};
use crate::ir::counters::add_cloned;
use crate::ir::simplify::simplify;

use super::super::ir_walk::{convert_stack_item, static_ir_cached};
use super::super::{is_get_local, is_set_local, make_push, register_id};
use super::helpers::{contains_inline, pop_instruction};
use super::walk::{ExecuteWalk, SecondGet};

impl ExecuteWalk<'_, '_> {
    /// Inline setlocal static-register recording.
    pub(super) fn inline_substitute(&mut self, ins: &Avm2Instruction, def_code: i32) {
        if !contains_inline(self.inline_ins, ins) || !is_set_local(def_code) {
            return;
        }
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        let prev_code = idx_usize
            .checked_sub(1)
            .and_then(|pos| self.replacements.code_ref().code.get(pos))
            .map(|prev| prev.definition.code);
        let dup_ok = prev_code == Some(op::Dup) && !self.jump_targets.contains(&(self.idx - 2));
        let plain_ok = !self.jump_targets.contains(&(self.idx - 1));
        if dup_ok || plain_ok {
            let reg_id = register_id(ins);
            if let Some(value) = self.registers.get_id(reg_id) {
                let not_coerced = must_with_item(value, |item| item.get_not_coerced(value));
                // Record conversion once here; every
                // later substitution shares this IR.
                let ir = convert_stack_item(
                    &mut self.stack,
                    &self.local_data.shared,
                    &self.local_data.state,
                    not_coerced,
                );
                self.static_reg_ir.insert(reg_id, ir);
                self.static_regs.insert(reg_id, not_coerced);
            }
            if let Some(pop) = pop_instruction(ins.get_address()) {
                self.replacements.put(idx_usize, pop);
            }
            self.min_changed_ip = self.min_changed_ip.min(self.idx);
            if !self.replacements.batch_branches() {
                self.important_offsets.take();
            }
        }
    }

    /// First static-getlocal substitution; `false`
    /// stops the walk (rewrites `ins` in place).
    pub(super) fn static_getlocal_first(
        &mut self,
        ins: &mut Avm2Instruction,
        def_code: i32,
    ) -> bool {
        if !is_get_local(def_code) {
            return true;
        }
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        let reg_id = register_id(ins);
        let allowed = self
            .guard
            .allowed(self.replacements.code_ref(), reg_id, idx_usize);
        if let Some(static_value) = self.static_regs.get(&reg_id).filter(|_| allowed) {
            if self.stack.is_empty() {
                return false;
            }
            let _ = self.stack.pop_entry_impl();
            let Some(pushins) = make_push(self.abc, *static_value) else {
                return false;
            };
            self.replacements.put(idx_usize, pushins.dup());
            self.min_changed_ip = self.min_changed_ip.min(self.idx);
            let ir = static_ir_cached(
                &mut self.stack,
                &self.local_data.shared,
                &self.local_data.state,
                reg_id,
                *static_value,
                self.static_reg_ir,
            );
            add_cloned(1);
            self.stack.push_ir(*static_value, ir);
            *ins = pushins;
            if !self.replacements.batch_branches() {
                self.important_offsets.take();
            }
        }
        true
    }

    /// Ok-code check (with the empty-array
    /// GetProperty exception).
    pub(super) fn ok_check(&mut self, def_code: i32) -> bool {
        let mut ok = super::super::branch::is_ok_code(def_code);
        if def_code == op::GetProperty {
            ok = false;
            if let Some(avi) = self
                .stack
                .peek_rc()
                .as_ref()
                .and_then(|item| item.as_item::<GetPropertyAvm2Item>())
                && let Some(array) = must_rc(avi.object).as_item::<NewArrayAvm2Item>()
                && array.values.is_empty()
            {
                self.stack.pop();
                self.stack
                    .push(alloc_current(Box::new(UndefinedAvm2Item::new(None, None))));
                ok = true;
            }
        }
        ok
    }

    /// Second static-getlocal check.
    pub(super) fn static_getlocal_second(
        &mut self,
        ins: &Avm2Instruction,
        def_code: i32,
    ) -> SecondGet {
        if !is_get_local(def_code) {
            return SecondGet::Proceed;
        }
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        let reg_id = register_id(ins);
        let allowed = self
            .guard
            .allowed(self.replacements.code_ref(), reg_id, idx_usize);
        if let Some(static_value) = self.static_regs.get(&reg_id).filter(|_| allowed) {
            if self.stack.is_empty() {
                return SecondGet::Return;
            }
            let _ = self.stack.pop_entry_impl();
            let ir = static_ir_cached(
                &mut self.stack,
                &self.local_data.shared,
                &self.local_data.state,
                reg_id,
                *static_value,
                self.static_reg_ir,
            );
            add_cloned(1);
            self.stack.push_ir(*static_value, ir);
            SecondGet::Proceed
        } else if reg_id > 0 {
            SecondGet::Break
        } else {
            SecondGet::Proceed
        }
    }
    /// Dup-top simplification.
    pub(super) fn dup_top(&mut self, def_code: i32) {
        if def_code == op::Dup
            && let Some((top, top_ir)) = self.stack.pop_entry_impl()
        {
            let top_rc = must_rc(top);
            let simplified = top_rc.simplify("", top);
            // IR twin: simplify the recorded IR (shared,
            // no tree clone), converting on demand only
            // when the entry carried none.
            let simplified_ir = match top_ir {
                Some(ir) => simplify(&ir, "", &mut self.stack.ir_eval),
                None => convert_stack_item(
                    &mut self.stack,
                    &self.local_data.shared,
                    &self.local_data.state,
                    simplified,
                ),
            };
            self.stack.push_ir(simplified, simplified_ir);
        }
    }

    /// Pop-of-newfunction removal; `true` when the
    /// step continues at the shifted index.
    pub(super) fn pop_new_function(&mut self, ins: &Avm2Instruction, def_code: i32) -> bool {
        if def_code != op::Pop || self.stack.is_empty() {
            return false;
        }
        let is_new_function = self
            .stack
            .peek_rc()
            .as_ref()
            .and_then(|item| item.as_item::<NewFunctionAvm2Item>())
            .is_some();
        if !is_new_function {
            return false;
        }
        self.replacements.flush(&mut *self.body);
        self.body_rc = Rc::new(self.body.clone());
        let idx_usize = usize::try_from(self.idx).unwrap_or(usize::MAX);
        let fins_address = self
            .stack
            .peek_rc()
            .as_ref()
            .and_then(|item| item.get_src())
            .map(|src| must_source_rc(src).get_address());
        let mut fidx_removed: Option<usize> = None;
        if let Some(address) = fins_address
            && let Some(fidx) = self
                .replacements
                .code_ref()
                .code
                .iter()
                .position(|candidate| {
                    candidate.get_address() == address
                        && candidate.definition.code == op::NewFunction
                })
        {
            self.replacements
                .code_ref_mut()
                .remove_instruction(i32::try_from(fidx).unwrap_or(-1), Some(&mut *self.body));
            fidx_removed = Some(fidx);
            self.min_changed_ip = self
                .min_changed_ip
                .min(i32::try_from(fidx).unwrap_or(i32::MAX));
        }
        let pop_address = ins.get_address();
        let pop_code = ins.definition.code;
        if let Some(nidx) = self
            .replacements
            .code_ref()
            .code
            .iter()
            .position(|candidate| {
                candidate.get_address() == pop_address && candidate.definition.code == pop_code
            })
        {
            self.replacements
                .code_ref_mut()
                .remove_instruction(i32::try_from(nidx).unwrap_or(-1), Some(&mut *self.body));
            self.min_changed_ip = self
                .min_changed_ip
                .min(i32::try_from(nidx).unwrap_or(i32::MAX));
        }
        // Java continues at indexOf(nins):
        // the instruction after the removed
        // pop, shifted by the newfunction
        // removal when it preceded the pop.
        let removed_before = usize::from(fidx_removed.is_some_and(|fidx| fidx < idx_usize));
        self.idx = i32::try_from(idx_usize).unwrap_or(i32::MAX)
            - i32::try_from(removed_before).unwrap_or(0);
        if self.idx < 0 {
            self.idx = 0;
        }
        self.important_offsets.take();
        self.replacements.invalidate_control_flow();
        self.path_invalidated = true;
        true
    }
}
