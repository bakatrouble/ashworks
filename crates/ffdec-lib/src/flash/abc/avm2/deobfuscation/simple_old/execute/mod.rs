// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimpleOld.executeInstructions`
//! (symbolic execution folding constant branches; see
//! `super` module doc). Documented deviation: the
//! static-register substitution carries a conservative
//! reassignment guard (see `super::substitution_guard`).

mod helpers;
mod walk;
mod walk_subst;

pub(super) use helpers::pop_instruction;
pub use walk::{CodeUnderEdit, RegisterTracking, WalkInputs};

use std::cell::RefCell;
use std::rc::Rc;

use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::scope_stack::ScopeStack;
use crate::graph::translate_stack::TranslateStack;

use super::substitution_guard::SubstitutionGuard;
use walk::{ExecutionCursor, TranslationState};

#[must_use]
pub fn execute_instructions(
    code: &mut CodeUnderEdit<'_, '_>,
    registers: &mut RegisterTracking<'_>,
    inputs: &WalkInputs<'_>,
    start: usize,
) -> (bool, i32) {
    let execution_start = i32::try_from(start).unwrap_or(i32::MAX);
    let guard = SubstitutionGuard::new(code.replacements.code_ref(), inputs.inline_ins);
    let mut translation = TranslationState {
        output: Vec::new(),
        stack: TranslateStack::new(Some(String::new())),
        local_reg_types: fast_hash_map(),
        local_reg_assignment_ips: fast_hash_map(),
        scope_stack: ScopeStack::new(true),
        local_scope_stack: ScopeStack::new(true),
        max_temp_index: 0,
        set_local_pos_to_get_local_pos: Rc::new(RefCell::new(fast_hash_map())),
        bottom_set_locals: Rc::new(RefCell::new(Vec::new())),
        guard,
        // Hoisted per-instruction body snapshot:
        // refreshed after every in-loop flush so
        // ctx readers never see a staler snapshot
        // than the previous per-instruction clone.
        body_rc: Rc::new(code.body.clone()),
    };
    let mut cursor = ExecutionCursor {
        execution_start,
        idx: execution_start,
        instructions_processed: 0,
        linear_execution: true,
        execution_path: Vec::new(),
        path_invalidated: false,
        min_changed_ip: i32::MAX,
    };
    walk::run_execution(code, registers, &mut translation, &mut cursor, inputs)
}
