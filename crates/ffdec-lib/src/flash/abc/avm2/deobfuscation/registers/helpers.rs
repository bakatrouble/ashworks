// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dead helpers of `AVM2DeobfuscatorRegisters`
//! (Java `getRegisters`/`replaceSingleUseRegisters`,
//! AVM2DeobfuscatorRegisters.java:81-103,200-225;
//! never called upstream, ported for fidelity).
//!
//! Documented deviations: `setInss` membership is
//! structural (address + opcode), not identity; a
//! missing constant-pool entry or result skips the
//! replacement (Java dereferences null there).

use std::collections::HashSet;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_LOCAL_REG_INDEX;
use crate::graph::graph_source_item::GraphSourceItem;

use super::super::simple::deobfuscate_pop_instruction;
use super::super::simple_old::{is_get_local, is_set_local, register_id};

/// Registers used in the code (Java `getRegisters`).
#[must_use]
pub fn get_registers(code: &Avm2Code) -> HashSet<i32> {
    let mut regs = HashSet::new();
    for ins in &code.code {
        if is_set_local(ins.definition.code) || is_get_local(ins.definition.code) {
            regs.insert(register_id(ins));
        } else {
            for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
                if *operand_kind == DAT_LOCAL_REG_INDEX {
                    let reg_id = ins.operands.get(operand_pos).copied().unwrap_or(0);
                    regs.insert(reg_id);
                }
            }
        }
    }
    regs
}

/// Replaces single-use registers (Java
/// `replaceSingleUseRegisters`; the unused Java
/// parameters classIndex/isStatic/scriptIndex/
/// trait/methodInfo are dropped).
#[expect(clippy::implicit_hasher, reason = "Java Map is the port HashMap")]
pub fn replace_single_use_registers(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Abc,
    single_registers: &crate::graph::fast_hasher::FastHashMap<
        i32,
        crate::graph::item_arena::ItemId,
    >,
    set_inss: Option<&[Avm2Instruction]>,
) {
    let mut i: i32 = 0;
    while i < i32::try_from(code.code.len()).unwrap_or(i32::MAX) {
        let index = usize::try_from(i).unwrap_or(usize::MAX);
        let Some(ins) = code
            .code
            .get(index)
            .map(crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction::dup)
        else {
            break;
        };
        let def_code = ins.definition.code;
        let listed = set_inss.is_none_or(|set_inss| {
            set_inss.iter().any(|candidate| {
                candidate.get_address() == ins.get_address()
                    && candidate.definition.code == def_code
            })
        });
        if listed && is_set_local(def_code) {
            let reg_id = register_id(&ins);
            if single_registers.contains_key(&reg_id) {
                let pop = deobfuscate_pop_instruction(ins.get_address());
                code.replace_instruction(i, pop, Some(body));
            }
        }
        if is_get_local(def_code) {
            let reg_id = register_id(&ins);
            if let Some(item) = single_registers.get(&reg_id)
                && let Some(result) =
                    crate::graph::item_arena::with_item(*item, |item| item.get_result())
                        .unwrap_or_default()
                && let Some(pushins) = super::super::simple::make_push_ecma(abc, &result)
            {
                code.replace_instruction(i, pushins, Some(body));
            }
        }
        i += 1;
    }
}
