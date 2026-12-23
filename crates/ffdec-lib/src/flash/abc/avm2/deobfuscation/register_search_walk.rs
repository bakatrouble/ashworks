// SPDX-License-Identifier: LGPL-3.0-or-later
//! Register-search walk of `register_search`
//! (split for the layout limit).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Exception, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX;
use crate::flash::abc::avm2::instructions::ins_behavior::{InsTranslateCtx, behavior_for};
use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::fast_hasher::{FastHashMap, FastHashSet, fast_hash_map};
use crate::graph::item_arena::{ItemId, alloc_current, ids_from_nodes};
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::not_compile_time_item::NotCompileTimeItem;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::counters::increment_path_counter;
use crate::ir::node::Node;

use super::register_search::{VisitCodeInputs, branch_targets, is_branch};
use super::simple_walk::{
    is_get_local, is_set_local, local_reserved_count, register_id, required_pops,
};

/// Exception-target wiring of the register search.
fn seed_exception_targets(
    code: &Avm2Code,
    body: &MethodBody,
) -> HashMap<i32, Vec<(Exception, i32)>> {
    let mut exception_targets: HashMap<i32, Vec<(Exception, i32)>> = HashMap::new();
    for exception in &body.exceptions {
        let Ok(start_ip) = code.adr2pos_nearest(i64::from(exception.from_offset), true) else {
            continue;
        };
        let Ok(target_ip) = code.adr2pos_nearest(i64::from(exception.target_offset), true) else {
            continue;
        };
        exception_targets
            .entry(start_ip)
            .or_default()
            .push((exception.clone(), target_ip));
    }

    exception_targets
}

/// Initial register cells of the register search.
fn seed_local_regs(abc: &Rc<Abc>, body: &MethodBody) -> FastHashMap<i32, ItemId> {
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
    local_regs.insert(0, alloc_current(Box::new(NullAvm2Item::new(None, None))));
    local_regs
}

/// Outcome of one walk step.
enum VisitOutcome {
    Next,
    Break,
    Found(i32, Avm2Instruction),
    Fail,
}

/// Mutable state of the register search.
pub(crate) struct VisitWalk<'a> {
    code: &'a Avm2Code,
    code_rc: &'a Rc<Avm2Code>,
    abc: &'a Rc<Abc>,
    body_rc: Rc<MethodBody>,
    local_data: &'a mut LocalDataParts,
    ignored: &'a HashSet<i32>,
    ignored_gets: &'a HashSet<i32>,
    is_static: bool,
    exception_targets: HashMap<i32, Vec<(Exception, i32)>>,
    local_regs: FastHashMap<i32, ItemId>,
    local_reg_types: FastHashMap<i32, ItemId>,
    local_reg_assignment_ips: FastHashMap<i32, i32>,
    scope_stack: ScopeStack,
    local_scope_stack: ScopeStack,
    output: Vec<ItemId>,
    max_temp_index: i32,
    set_local_pos_to_get_local_pos: Rc<RefCell<FastHashMap<i32, FastHashSet<i32>>>>,
    bottom_set_locals: Rc<RefCell<Vec<usize>>>,
    end_idx: i32,
    visited: Vec<bool>,
    queue: VecDeque<(i32, TranslateStack)>,
}

impl<'a> VisitWalk<'a> {
    /// Seeds walk state from the visit arguments.
    pub(crate) fn new(args: VisitCodeInputs<'a>) -> Self {
        let VisitCodeInputs {
            code,
            code_rc,
            body,
            abc,
            local_data,
            ignored,
            ignored_gets,
            is_static,
        } = args;
        // hoist the per-instruction
        // `Rc::new(body.clone())` (body is immutable
        // during this walk; Java shares the object).
        let mut queue: VecDeque<(i32, TranslateStack)> = VecDeque::new();
        queue.push_back((0, TranslateStack::new(Some("deo".to_string()))));
        Self {
            code,
            code_rc,
            abc,
            body_rc: Rc::new(body.clone()),
            local_data,
            ignored,
            ignored_gets,
            is_static,
            exception_targets: seed_exception_targets(code, body),
            local_regs: seed_local_regs(abc, body),
            local_reg_types: fast_hash_map(),
            local_reg_assignment_ips: fast_hash_map(),
            scope_stack: ScopeStack::new(true),
            local_scope_stack: ScopeStack::new(true),
            output: Vec::new(),
            max_temp_index: 0,
            set_local_pos_to_get_local_pos: Rc::new(RefCell::new(fast_hash_map())),
            bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
            end_idx: i32::try_from(code.code.len()).unwrap_or(i32::MAX) - 1,
            visited: vec![false; code.code.len()],
            queue,
        }
    }

    /// Drives the queue until a register use is found.
    pub(crate) fn run(&mut self) -> Option<(i32, Avm2Instruction)> {
        while let Some((mut idx, mut stack)) = self.queue.pop_front() {
            loop {
                match self.step(&mut idx, &mut stack) {
                    VisitOutcome::Next => {}
                    VisitOutcome::Break => break,
                    VisitOutcome::Found(reg_id, ins) => return Some((reg_id, ins)),
                    VisitOutcome::Fail => return None,
                }
            }
        }
        None
    }

    /// Translates one instruction into the output chain.
    fn translate_ins(
        &mut self,
        ins: &Avm2Instruction,
        def_code: i32,
        idx: i32,
        stack: &mut TranslateStack,
    ) {
        let mut ctx = InsTranslateCtx {
            local_data: &mut *self.local_data,
            stack,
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
            ip: idx,
            max_temp_index: &mut self.max_temp_index,
            set_local_pos_to_get_local_pos: self.set_local_pos_to_get_local_pos.clone(),
            bottom_set_locals: self.bottom_set_locals.clone(),
            this_has_default_to_primitive: true,
            local_reg_assignment_ips: &mut self.local_reg_assignment_ips,
            code: Some(self.code_rc.clone()),
        };
        if let Some(behavior) = behavior_for(def_code) {
            behavior.translate(&mut ctx);
        }
    }

    /// Register of a watched local/Operand of `ins`.
    fn scan_found(&self, ins: &Avm2Instruction, def_code: i32) -> Option<i32> {
        if is_set_local(def_code) {
            let reg_id = register_id(ins);
            if !self.ignored.contains(&reg_id) {
                return Some(reg_id);
            }
        } else if is_get_local(def_code) {
            let reg_id = register_id(ins);
            if !self.ignored.contains(&reg_id) && !self.ignored_gets.contains(&reg_id) {
                return Some(reg_id);
            }
        } else if def_code != op::Kill && def_code != op::Debug {
            for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
                // DAT_LOCAL_REG_INDEX value
                // (definition_table constant).
                if *operand_kind == DAT_LOCAL_REG_INDEX {
                    let reg_id = ins.operands.get(operand_pos).copied().unwrap_or(0);
                    if !self.ignored.contains(&reg_id) {
                        return Some(reg_id);
                    }
                }
            }
        }

        None
    }

    /// Advances one instruction of the current path.
    fn step(&mut self, idx: &mut i32, stack: &mut TranslateStack) -> VisitOutcome {
        increment_path_counter();
        if *idx > self.end_idx || *idx < 0 {
            return VisitOutcome::Break;
        }
        let index = usize::try_from(*idx).unwrap_or(usize::MAX);
        if self.visited[index] {
            return VisitOutcome::Break;
        }
        self.visited[index] = true;

        if let Some(pairs) = self.exception_targets.get(&*idx).cloned() {
            for (exception, target_ip) in pairs {
                let mut target_stack = stack.clone();
                target_stack.push(alloc_current(Box::new(ExceptionAvm2Item::new(exception))));
                self.queue.push_back((target_ip, target_stack));
            }
        }

        let ins = self.code.code[index].dup();
        let def_code = ins.definition.code;
        let required = required_pops(&ins, Some(self.abc));
        if i32::try_from(stack.size()).unwrap_or(i32::MAX) < required {
            return VisitOutcome::Break;
        }
        if matches!(def_code, op::ReturnValue | op::Throw | op::ReturnVoid) {
            return VisitOutcome::Break;
        }
        {
            let taken = stack.take_connected_output().unwrap_or_default();
            let mut combined = ids_from_nodes(taken);
            combined.append(&mut self.output);
            let combined = combined.into_iter().map(Node::from_id).collect();
            stack.set_connected_output(0, combined, None);
        }
        self.translate_ins(&ins, def_code, *idx, stack);
        if let Some(restored) = stack.take_connected_output() {
            let mut restored = ids_from_nodes(restored);
            restored.append(&mut self.output);
            self.output = restored;
        }

        if let Some(reg_id) = self.scan_found(&ins, def_code) {
            return VisitOutcome::Found(reg_id, ins);
        }
        *idx += 1;
        if def_code == op::Jump {
            match self.code.adr2pos_nearest(ins.get_target_address(), true) {
                Ok(pos) => *idx = pos,
                Err(_) => return VisitOutcome::Fail,
            }
        }
        if is_branch(&ins) {
            let branches = branch_targets(self.code, &ins);
            if !branches.is_empty() {
                *idx = branches[0];
                for next in branches.iter().skip(1) {
                    let next_usize = usize::try_from(*next).unwrap_or(usize::MAX);
                    if next_usize < self.visited.len() && self.visited[next_usize] {
                        continue;
                    }
                    self.queue.push_back((*next, stack.clone()));
                }
            }
        }
        VisitOutcome::Next
    }
}
