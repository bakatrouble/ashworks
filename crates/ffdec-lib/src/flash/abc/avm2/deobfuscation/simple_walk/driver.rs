// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constant-branch folding driver (split from
//! `simple_walk` mod for the layout limit;
//!): Java `removeObfuscationIfs`
//! driver loop over `execute_instructions`.

use crate::flash::abc::avm2::deobfuscation::simple_walk::execute::{
    CodeUnderEdit, RegisterTracking, WalkInputs,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;

use super::branch;
use super::execute;
use super::replacements::InstructionReplacements;
use super::{
    ResettableLocalRegs, is_get_local, is_set_local, local_reserved_count, new_local_data,
    register_id, required_pops,
};
use crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;

fn jump_targets(code: &Avm2Code) -> Vec<i32> {
    let mut ret = Vec::new();
    for ins in &code.code {
        if ins.definition.code == op::Jump
            && let Ok(pos) = code.adr2pos_nearest(ins.get_target_address(), true)
        {
            ret.push(pos);
        }
    }
    ret
}

/// Arguments for [`remove_obfuscation_ifs`].
pub struct RemoveObfuscationIfsInputs<'a> {
    pub code: &'a mut Avm2Code,
    pub code_rc: &'a Rc<Avm2Code>,
    pub body: &'a mut MethodBody,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub inline_ins: &'a [Avm2Instruction],
}

/// Seeds the static-register table from inline getlocal
/// instructions (setup phase of [`remove_obfuscation_ifs`]).
fn seed_static_regs(inline_ins: &[Avm2Instruction]) -> FastHashMap<i32, ItemId> {
    let mut static_regs: FastHashMap<i32, ItemId> = fast_hash_map();
    for ins in inline_ins {
        if is_get_local(ins.definition.code) {
            static_regs.insert(
                register_id(ins),
                alloc_current(Box::new(UndefinedAvm2Item::new(
                    Some(Rc::new(ins.dup())),
                    None,
                ))),
            );
        }
    }
    static_regs
}

/// Constant-branch folding driver (Java
/// `removeObfuscationIfs`).
pub fn remove_obfuscation_ifs(args: RemoveObfuscationIfsInputs) {
    let RemoveObfuscationIfsInputs {
        code,
        code_rc,
        body,
        abc,
        script_index,
        class_index,
        is_static,
        inline_ins,
    } = args;
    if code.code.is_empty() {
        return;
    }
    let mut static_regs = seed_static_regs(inline_ins);
    let mut static_reg_ir = HashMap::new();
    if code.code.is_empty() {
        return;
    }
    let mut targets = jump_targets(code);
    let mut local_data = new_local_data(body, abc, script_index, class_index);
    let reserved = local_reserved_count(abc, body);
    let mut registers =
        ResettableLocalRegs::new(reserved, i32::try_from(body.max_locals).unwrap_or(0));
    let mut replacements = InstructionReplacements::new(code);
    let mut important_offsets: Option<HashSet<i64>> = Some(
        replacements
            .code_ref()
            .get_important_offsets(Some(body), is_static),
    );

    loop {
        let mut i = 0_usize;
        while i < replacements.code_ref().code.len() {
            // borrow first (no per-start
            // instruction clone on skipped starts).
            let (ins_code, is_inline_setlocal, static_hit) = {
                let ins = &replacements.code_ref().code[i];
                if required_pops(ins, Some(abc)) > 0 {
                    i += 1;
                    continue;
                }
                let inline_hit = inline_ins.iter().any(|candidate| {
                    candidate.definition.code == ins.definition.code
                        && GraphSourceItem::get_address(candidate)
                            == GraphSourceItem::get_address(ins)
                });
                let static_hit = is_get_local(ins.definition.code)
                    && static_regs.contains_key(&register_id(ins));
                (
                    ins.definition.code,
                    inline_hit && is_set_local(ins.definition.code),
                    static_hit,
                )
            };
            // No-op start filter: `execute_instructions`
            // translates the first instruction, applies
            // inline-setlocal / static-getlocal handling,
            // then breaks when the instruction is not in
            // the ok set — with no replacements recorded.
            // Java runs those starts too; skipping them
            // here is output-identical.
            if !branch::is_ok_code(ins_code) && !is_inline_setlocal && !static_hit {
                i += 1;
                continue;
            }
            registers.reset();
            let _ = (script_index, class_index);
            let mut code_ctx = CodeUnderEdit {
                replacements: &mut replacements,
                body: &mut *body,
                important_offsets: &mut important_offsets,
            };
            let mut register_ctx = RegisterTracking {
                static_regs: &mut static_regs,
                static_reg_ir: &mut static_reg_ir,
                local_data: &mut local_data,
                registers: &mut registers,
            };
            let (changed, min_changed) = execute::execute_instructions(
                &mut code_ctx,
                &mut register_ctx,
                &WalkInputs {
                    abc,
                    code_rc,
                    inline_ins,
                    jump_targets: &targets,
                    is_static,
                },
                i,
            );
            if changed && min_changed >= 0 && min_changed < i32::try_from(i + 1).unwrap_or(i32::MAX)
            {
                i = usize::try_from(min_changed).unwrap_or(0);
                continue;
            }
            i += 1;
        }
        replacements.flush(body);
        let branches_changed = replacements.flush_branches(body);
        if branches_changed {
            replacements.code_ref_mut().remove_dead_code(body);
            remove_zero_jumps(replacements.code_ref_mut(), body);
            important_offsets = None;
            targets = jump_targets(replacements.code_ref());
        } else {
            break;
        }
    }
}
