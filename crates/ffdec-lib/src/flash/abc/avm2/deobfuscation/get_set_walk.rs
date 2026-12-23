// SPDX-License-Identifier: LGPL-3.0-or-later
//! Get/set re-execution walk of `get_set`
//! (split for the layout limit).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_shared_hooks;
use crate::graph::fast_hasher::{FastHashMap, FastHashSet, fast_hash_map};
use crate::graph::item_arena::{ItemId, alloc_current};
use crate::graph::model::local_data::{CreateInputs, LocalDataParts};
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::counters::increment_path_counter;
use crate::ir::node::Node;

use super::get_set::{
    EXECUTION_LIMIT, ExecuteInstructionsInputs, is_get_local, is_if_type_code, is_set_local,
    local_reserved_count, register_id,
};

/// Outcome of one re-execution step.
enum GetSetOutcome {
    Next,
    Break,
    Return,
}

/// Outcome of the advance tail of a step.
enum AdvanceOutcome {
    Normal,
    Ifed,
    Return,
}

/// Mutable state of the get/set re-execution.
pub(crate) struct GetSetWalk<'a> {
    code: &'a mut Avm2Code,
    body: &'a mut MethodBody,
    abc: &'a Rc<Abc>,
    code_rc: &'a Rc<Avm2Code>,
    is_static: bool,
    local_data: LocalDataParts,
    local_regs: FastHashMap<i32, ItemId>,
    local_reg_types: FastHashMap<i32, ItemId>,
    local_reg_assignment_ips: FastHashMap<i32, i32>,
    scope_stack: ScopeStack,
    local_scope_stack: ScopeStack,
    stack: TranslateStack,
    output: Vec<ItemId>,
    max_temp_index: i32,
    set_local_pos_to_get_local_pos: Rc<RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    bottom_set_locals: Rc<RefCell<Vec<usize>>>,
    body_rc: Rc<MethodBody>,
    end_idx: usize,
    idx: i32,
    processed: i32,
}

impl<'a> GetSetWalk<'a> {
    /// Seeds walk state from the execute arguments.
    pub(crate) fn new(args: ExecuteInstructionsInputs<'a>) -> Self {
        let ExecuteInstructionsInputs {
            code,
            body,
            abc,
            script_index,
            class_index,
            is_static,
            start,
            code_rc,
        } = args;
        let end_idx = code.code.len().saturating_sub(1);
        let mut local_data = LocalDataParts::create(
            script_index,
            &CreateInputs {
                call_stack: vec![Rc::new(body.clone())],
                abc,
                local_reg_names: HashMap::new(),
                fully_qualified_names: Vec::new(),
                seen_methods: HashSet::new(),
                swf_version: -1,
                used_deobfuscations: HashSet::new(),
                class_index,
            },
        );
        install_shared_hooks(&mut local_data.shared);
        let reserved = local_reserved_count(abc, body);
        let max_regs = i32::try_from(body.max_locals).unwrap_or(0);
        let mut local_regs: FastHashMap<i32, ItemId> = fast_hash_map();
        for reg in 0..reserved {
            local_regs.insert(
                reg,
                alloc_current(Box::new(NotCompileTimeItem::new(
                    None,
                    None,
                    Some(alloc_current(Box::new(UndefinedAvm2Item::new(None, None)))),
                ))),
            );
        }
        for reg in reserved..max_regs {
            local_regs.insert(
                reg,
                alloc_current(Box::new(UndefinedAvm2Item::new(None, None))),
            );
        }
        // hoist the per-instruction
        // `Rc::new(body.clone())`; refreshed after
        // the in-loop `remove_instruction` sites.
        let body_rc = Rc::new(body.clone());
        Self {
            code,
            body,
            abc,
            code_rc,
            is_static,
            local_data,
            local_regs,
            local_reg_types: fast_hash_map(),
            local_reg_assignment_ips: fast_hash_map(),
            scope_stack: ScopeStack::new(true),
            local_scope_stack: ScopeStack::new(true),
            stack: TranslateStack::new(None),
            output: Vec::new(),
            max_temp_index: 0,
            set_local_pos_to_get_local_pos: Rc::new(RefCell::new(fast_hash_map())),
            bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
            body_rc,
            end_idx,
            idx: i32::try_from(start).unwrap_or(i32::MAX),
            processed: 0,
        }
    }

    /// Drives the re-execution until the watched
    /// pattern ends.
    pub(crate) fn run(&mut self) {
        while self.idx >= 0 && self.idx <= i32::try_from(self.end_idx).unwrap_or(i32::MAX) {
            increment_path_counter();
            if self.processed > EXECUTION_LIMIT {
                break;
            }
            let index = usize::try_from(self.idx).unwrap_or(usize::MAX);
            let Some(ins) = self.code.code.get(index).map(Avm2Instruction::dup) else {
                break;
            };
            match self.step(&ins, index) {
                GetSetOutcome::Next => {}
                GetSetOutcome::Break => break,
                GetSetOutcome::Return => return,
            }
        }
    }

    /// Self-assignment replacement (`setlocal r`
    /// over the same register on the stack top).
    fn try_replace_set_local(
        &mut self,
        ins: &Avm2Instruction,
        ins_code: i32,
        index: usize,
    ) -> bool {
        if is_set_local(ins_code) {
            let reg_id = register_id(ins);
            let top_is_same_reg = self
                .stack
                .peek_rc()
                .as_ref()
                .and_then(|item| item.as_item::<LocalRegAvm2Item>())
                .is_some_and(|local| local.reg_index == reg_id);
            if !self.stack.is_empty() && top_is_same_reg {
                self.stack.pop();
                if let Some(pop_def) = instruction_set_at(op::Pop) {
                    let replacement = pop_def.clone();
                    if let Some(slot) = self.code.code.get_mut(index) {
                        slot.definition = replacement;
                        slot.operands.clear();
                    }
                }
                self.idx += 1;
                self.processed += 1;
                return true;
            }
        }

        false
    }

    /// Adjacent `newfunction; pop` removal.
    fn try_remove_new_function(&mut self, ins_code: i32, index: usize) -> bool {
        if ins_code != op::NewFunction {
            return false;
        }
        if self
            .code
            .code
            .get(index + 1)
            .is_some_and(|next| next.definition.code == op::Pop)
        {
            self.code.remove_instruction(
                i32::try_from(index + 1).unwrap_or(-1),
                Some(&mut *self.body),
            );
            self.code
                .remove_instruction(self.idx, Some(&mut *self.body));
            self.body_rc = Rc::new(self.body.clone());
            return true;
        }
        false
    }

    /// Translates one instruction; `false` when the
    /// stack underflows.
    fn translate_ins(&mut self, ins: &Avm2Instruction, ins_code: i32) -> bool {
        let required = behavior_for(ins_code)
            .map_or(0, |behavior| behavior.stack_pop_count(ins, Some(self.abc)));
        // SetLocal always pops one in Java
        // `getStackPopCount`; the port's
        // dynamic-self.stack placeholder reports 0.
        let required = if is_set_local(ins_code) {
            required.max(1)
        } else {
            required
        };
        if i32::try_from(self.stack.size()).unwrap_or(i32::MAX) < required {
            return false;
        }
        let taken = self.stack.take_connected_output().unwrap_or_default();
        let mut combined: Vec<ItemId> = taken.into_iter().map(Node::into_id).collect();
        combined.append(&mut self.output);
        let combined = combined.into_iter().map(Node::from_id).collect();
        self.stack.set_connected_output(0, combined, None);
        let mut ctx = InsTranslateCtx {
            local_data: &mut self.local_data,
            stack: &mut self.stack,
            ins: Rc::new(ins.dup()),
            output: &mut self.output,
            path: "",
            line_start_instruction: None,
            local_regs: &mut self.local_regs,
            local_reg_types: &mut self.local_reg_types,
            scope_stack: &mut self.scope_stack,
            local_scope_stack: &mut self.local_scope_stack,
            method_body: Some(self.body_rc.clone()),
            is_static: self.is_static,
            ip: self.idx,
            max_temp_index: &mut self.max_temp_index,
            set_local_pos_to_get_local_pos: self.set_local_pos_to_get_local_pos.clone(),
            bottom_set_locals: self.bottom_set_locals.clone(),
            this_has_default_to_primitive: true,
            local_reg_assignment_ips: &mut self.local_reg_assignment_ips,
            code: Some(self.code_rc.clone()),
        };
        if let Some(behavior) = behavior_for(ins_code) {
            behavior.translate(&mut ctx);
        }
        let _ = ctx;
        if let Some(restored) = self.stack.take_connected_output() {
            let mut restored: Vec<ItemId> = restored.into_iter().map(Node::into_id).collect();
            restored.append(&mut self.output);
            self.output = restored;
        }

        true
    }

    /// Jump/if advance tail of a step.
    fn advance(&mut self, ins: &Avm2Instruction, ins_code: i32) -> AdvanceOutcome {
        let mut ifed = false;
        if ins_code == op::Jump {
            let target = ins.get_target_address();
            match self.code.adr2pos_nearest(target, true) {
                Ok(pos) => self.idx = pos,
                Err(_) => return AdvanceOutcome::Return,
            }
        } else if is_if_type_code(ins_code) {
            if self.stack.is_empty() {
                return AdvanceOutcome::Return;
            }
            self.stack.pop();
            ifed = true;
        } else {
            self.idx += 1;
        }
        self.processed += 1;
        if ifed {
            return AdvanceOutcome::Ifed;
        }
        AdvanceOutcome::Normal
    }

    /// One re-execution step.
    fn step(&mut self, ins: &Avm2Instruction, index: usize) -> GetSetOutcome {
        let ins_code = ins.definition.code;
        if self.try_replace_set_local(ins, ins_code, index) {
            return GetSetOutcome::Next;
        }
        if ins_code == op::NewFunction {
            if self.try_remove_new_function(ins_code, index) {
                return GetSetOutcome::Next;
            }
        } else if !self.translate_ins(ins, ins_code) {
            return GetSetOutcome::Return;
        }
        let ok = is_set_local(ins_code) || ins_code == op::Kill || is_get_local(ins_code);
        if !ok {
            return GetSetOutcome::Break;
        }
        match self.advance(ins, ins_code) {
            AdvanceOutcome::Normal => GetSetOutcome::Next,
            AdvanceOutcome::Ifed => GetSetOutcome::Break,
            AdvanceOutcome::Return => GetSetOutcome::Return,
        }
    }
}
