// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `AVM2DeobfuscatorSimpleOld.java`:
//! constant-branch folding via symbolic
//! re-execution + batched instruction
//! replacements. Parent of the RegistersOld
//! remover.
//!
//! Documented deviations:
//! - `FixItemCounterTranslateStack` is a plain
//!   `TranslateStack` (item counters only
//!   affect printing).
//! - `makePush` reuses existing pool entries
//!   only (Java's pool is mutable); missing
//!   entries fail the fold like Java's `null`.
//! - `inlineIns` membership is structural
//!   (address + opcode), not Java identity.
//! - `ExecutionResult` collection is dropped.

pub mod branch;
pub mod execute;
pub mod replacements;
pub(super) mod substitution_guard;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::true_item::TrueItem;
use crate::graph::not_compile_time_item::NotCompileTimeItem;

use self::replacements::InstructionReplacements;

pub(crate) fn is_set_local(code: i32) -> bool {
    matches!(
        code,
        op::SetLocal | op::SetLocal0 | op::SetLocal1 | op::SetLocal2 | op::SetLocal3
    )
}

pub(crate) fn is_get_local(code: i32) -> bool {
    matches!(
        code,
        op::GetLocal | op::GetLocal0 | op::GetLocal1 | op::GetLocal2 | op::GetLocal3
    )
}

pub(crate) fn register_id(ins: &Avm2Instruction) -> i32 {
    match ins.definition.code {
        op::GetLocal0 | op::SetLocal0 => 0,
        op::GetLocal1 | op::SetLocal1 => 1,
        op::GetLocal2 | op::SetLocal2 => 2,
        op::GetLocal3 | op::SetLocal3 => 3,
        _ => ins.operands.first().copied().unwrap_or(0),
    }
}

/// Required operand-stack pops (Java
/// `getStackPopCount`; setlocal minimum
/// patched over the dynamic placeholder).
#[must_use]
pub fn required_pops(ins: &Avm2Instruction, abc: Option<&Abc>) -> i32 {
    let required =
        behavior_for(ins.definition.code).map_or(0, |behavior| behavior.stack_pop_count(ins, abc));
    if is_set_local(ins.definition.code) {
        required.max(1)
    } else {
        required
    }
}

/// Resettable local registers (Java
/// `ResettableLocalRegs`).
pub struct ResettableLocalRegs {
    reserved: i32,
    count: i32,
    map: HashMap<i32, Box<dyn GraphTargetItem>>,
    changed: HashSet<i32>,
}

impl ResettableLocalRegs {
    /// Seeds registers (Java ctor).
    #[must_use]
    pub fn new(reserved: i32, max_regs: i32) -> Self {
        let count = reserved.max(max_regs);
        let mut map: HashMap<i32, Box<dyn GraphTargetItem>> = HashMap::new();
        for reg in 0..count {
            map.insert(reg, Self::initial_value(reg, reserved));
        }
        Self {
            reserved,
            count,
            map,
            changed: HashSet::new(),
        }
    }

    fn initial_value(reg: i32, reserved: i32) -> Box<dyn GraphTargetItem> {
        if reg < reserved {
            Box::new(NotCompileTimeItem::new(
                None,
                None,
                Some(Box::new(UndefinedAvm2Item::new(None, None))),
            ))
        } else {
            Box::new(UndefinedAvm2Item::new(None, None))
        }
    }

    /// Recorded put (Java `put` override).
    pub fn put(&mut self, reg: i32, value: Box<dyn GraphTargetItem>) {
        self.changed.insert(reg);
        self.map.insert(reg, value);
    }

    /// Restores changed registers (Java
    /// `reset`).
    pub fn reset(&mut self) {
        let changed: Vec<i32> = self.changed.drain().collect();
        for key in changed {
            if key >= 0 && key < self.count {
                self.map
                    .insert(key, Self::initial_value(key, self.reserved));
            } else {
                self.map.remove(&key);
            }
        }
    }

    /// Register map (Java `localRegs` view).
    pub fn map_mut(&mut self) -> &mut HashMap<i32, Box<dyn GraphTargetItem>> {
        &mut self.map
    }

    /// Register value clone (Java map get).
    #[must_use]
    pub fn get_cloned(&self, reg: i32) -> Option<Box<dyn GraphTargetItem>> {
        self.map.get(&reg).map(|item| item.clone_box())
    }
}

/// Push instruction for a compile-time item
/// (Java `makePush` + `AVM2ConstantPool.makePush`;
/// existing pool entries only — see module doc).
/// Pool vecs carry the dummy at index 0 (abc
/// parser), so `position()` is already the
/// 1-based operand (Java `indexOf` semantics,
/// AVM2ConstantPool.java `getDoubleId` :1114);
/// FLEX-256 fixed a stray `+ 1` here.
#[must_use]
pub fn make_push(abc: &Abc, item: &dyn GraphTargetItem) -> Option<Avm2Instruction> {
    if let Some(int_item) = item.as_any().downcast_ref::<IntegerValueAvm2Item>() {
        let value = int_item.value;
        if (-128..=127).contains(&value) {
            return Some(Avm2Instruction::new_with_code(0, op::PushByte, vec![value]));
        }
        if (-32768..=32767).contains(&value) {
            return Some(Avm2Instruction::new_with_code(
                0,
                op::PushShort,
                vec![value & 0xffff],
            ));
        }
        let index = abc
            .pool
            .ints
            .iter()
            .position(|candidate| *candidate == value)?;
        return Some(Avm2Instruction::new_with_code(
            0,
            op::PushInt,
            vec![i32::try_from(index).unwrap_or(i32::MAX)],
        ));
    }
    if let Some(double_item) = item.as_any().downcast_ref::<DoubleValueAvm2Item>() {
        let index = abc
            .pool
            .doubles
            .iter()
            .position(|candidate| *candidate == double_item.value.to_bits())?;
        return Some(Avm2Instruction::new_with_code(
            0,
            op::PushDouble,
            vec![i32::try_from(index).unwrap_or(i32::MAX)],
        ));
    }
    if let Some(string_item) = item.as_any().downcast_ref::<StringAvm2Item>() {
        let index = abc
            .pool
            .strings
            .iter()
            .position(|candidate| candidate.as_slice() == string_item.value.as_bytes())?;
        return Some(Avm2Instruction::new_with_code(
            0,
            op::PushString,
            vec![i32::try_from(index).unwrap_or(i32::MAX)],
        ));
    }
    if item.as_any().downcast_ref::<TrueItem>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushTrue, Vec::new()));
    }
    if item.as_any().downcast_ref::<FalseItem>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushFalse, Vec::new()));
    }
    if item.as_any().downcast_ref::<NullAvm2Item>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushNull, Vec::new()));
    }
    if item.as_any().downcast_ref::<UndefinedAvm2Item>().is_some() {
        return Some(Avm2Instruction::new_with_code(
            0,
            op::PushUndefined,
            Vec::new(),
        ));
    }
    None
}

/// Shared local data (Java `newLocalData`).
#[must_use]
pub fn new_local_data(
    body: &MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
) -> LocalData {
    LocalData::create(
        vec![Rc::new(body.clone())],
        abc,
        HashMap::new(),
        Vec::new(),
        HashSet::new(),
        -1,
        HashSet::new(),
        class_index,
        script_index,
    )
}

/// Local reserved count (Java
/// `MethodBody.getLocalReservedCount`).
#[must_use]
pub fn local_reserved_count(abc: &Abc, body: &MethodBody) -> i32 {
    let Some(method) = abc
        .methods
        .get(usize::try_from(body.method).unwrap_or(usize::MAX))
    else {
        return 1;
    };
    let mut pos = i32::try_from(method.params.len()).unwrap_or(0) + 1;
    if method.flags & 0x01 != 0 {
        pos += 1;
    }
    if method.flags & 0x04 != 0 {
        pos += 1;
    }
    pos
}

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

/// Constant-branch folding driver (Java
/// `removeObfuscationIfs`).
#[allow(
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    reason = "Java driver arity mirrors the upstream signature; the Java method ports section-by-section"
)]
pub fn remove_obfuscation_ifs(
    code: &mut Avm2Code,
    code_rc: &Rc<Avm2Code>,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    inline_ins: &[Avm2Instruction],
) {
    if code.code.is_empty() {
        return;
    }
    let mut static_regs: HashMap<i32, Box<dyn GraphTargetItem>> = HashMap::new();
    for ins in inline_ins {
        if is_get_local(ins.definition.code) {
            static_regs.insert(
                register_id(ins),
                Box::new(UndefinedAvm2Item::new(Some(Rc::new(ins.clone())), None)),
            );
        }
    }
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
            // FLEX-265: borrow first (no per-start
            // instruction clone on skipped starts).
            let (ins_code, is_inline_setlocal, static_hit) = {
                let ins = &replacements.code_ref().code[i];
                if required_pops(ins, Some(abc)) > 0 {
                    i += 1;
                    continue;
                }
                let inline_hit = inline_ins.iter().any(|candidate| {
                    candidate.definition.code == ins.definition.code
                        && crate::graph::graph_source_item::GraphSourceItem::get_address(candidate)
                            == crate::graph::graph_source_item::GraphSourceItem::get_address(ins)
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
            // here is output-identical (FLEX-265).
            if !branch::is_ok_code(ins_code) && !is_inline_setlocal && !static_hit {
                i += 1;
                continue;
            }
            registers.reset();
            let (changed, min_changed) = execute::execute_instructions(
                &mut replacements,
                &mut important_offsets,
                &mut static_regs,
                body,
                abc,
                &mut local_data,
                &mut registers,
                i,
                code_rc,
                inline_ins,
                &targets,
                is_static,
                script_index,
                class_index,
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
            crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps(
                replacements.code_ref_mut(),
                body,
            );
            important_offsets = None;
            targets = jump_targets(replacements.code_ref());
        } else {
            break;
        }
    }
}

/// Trap removal entry (Java
/// `avm2CodeRemoveTraps`).
pub fn avm2_code_remove_traps(
    code: &mut Avm2Code,
    body: &mut MethodBody,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
) {
    code.remove_dead_code(body);
    let code_rc = Rc::new(code.clone());
    remove_obfuscation_ifs(
        code,
        &code_rc,
        body,
        abc,
        script_index,
        class_index,
        is_static,
        &[],
    );
    crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps(code, body);
    crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_null_pushes(code, body);
}
