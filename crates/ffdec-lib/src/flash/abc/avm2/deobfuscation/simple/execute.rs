// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2DeobfuscatorSimple.executeInstructions`
//! (symbolic execution folding constant branches;
//! see `super` module doc for deviations).

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::local_data_area::LocalDataArea;
use crate::graph::graph_source_item::GraphSourceItem;

use super::ExecutionResult;
use super::execute_walk::ExecuteWalk;

/// Whether `ins` is the inline instruction
/// (structural address + opcode match; module doc).
pub(crate) fn is_inline(inline_ins: Option<&Avm2Instruction>, ins: &Avm2Instruction) -> bool {
    inline_ins.is_some_and(|candidate| {
        candidate.get_address() == ins.get_address()
            && candidate.definition.code == ins.definition.code
    })
}

/// Arguments for [`execute_instructions`].
pub struct ExecuteInstructionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, S> {
    pub static_regs: &'a1 mut HashMap<i32, EcmaValue, S>,
    pub code: &'a2 mut Avm2Code,
    pub body: &'a3 mut MethodBody,
    pub abc: &'a4 Rc<Abc>,
    pub local_data: &'a5 mut LocalDataArea,
    pub start_idx: i32,
    pub end_idx: i32,
    pub result: Option<&'a6 mut ExecutionResult>,
    pub inline_ins: Option<&'a7 Avm2Instruction>,
}

#[must_use]
pub fn execute_instructions<S: std::hash::BuildHasher>(
    args: ExecuteInstructionsArgs<'_, '_, '_, '_, '_, '_, '_, S>,
) -> bool {
    let mut walk = ExecuteWalk::new(args);
    walk.run()
}
