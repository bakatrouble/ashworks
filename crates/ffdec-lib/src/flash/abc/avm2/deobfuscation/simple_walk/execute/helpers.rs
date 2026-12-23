// SPDX-License-Identifier: LGPL-3.0-or-later
//! Instruction helpers of `execute_instructions` (split for the
//! <400-line layout limit).

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::flash::abc::avm2::instructions::instruction_set_at;
use crate::graph::graph_source_item::GraphSourceItem;

pub(super) fn pop_definition() -> Option<InstructionDefinition> {
    instruction_set_at(op::Pop).cloned()
}

pub(in crate::flash::abc::avm2::deobfuscation::simple_walk) fn pop_instruction(
    address: i64,
) -> Option<Avm2Instruction> {
    Some(Avm2Instruction::new(address, pop_definition()?, Vec::new()))
}

pub(super) fn contains_inline(inline_ins: &[Avm2Instruction], ins: &Avm2Instruction) -> bool {
    inline_ins.iter().any(|candidate| {
        candidate.get_address() == ins.get_address()
            && candidate.definition.code == ins.definition.code
    })
}
