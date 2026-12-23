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
pub mod driver;
pub mod execute;
pub(super) mod ir_walk;
pub mod replacements;
pub(super) mod substitution_guard;

pub use driver::remove_obfuscation_ifs;

use crate::flash::abc::avm2::deobfuscation::simple_walk::driver::RemoveObfuscationIfsInputs;
use crate::graph::item_enum::GraphItem;
use crate::graph::model::local_data::CreateInputs;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::Avm2CodeDupExt;
use crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_null_pushes;
use crate::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes::remove_zero_jumps;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;

use crate::flash::abc::types::traits::trait_convert::hook_install::install_shared_hooks;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::model::true_item::TrueItem;
use crate::graph::not_compile_time_item::NotCompileTimeItem;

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
    map: FastHashMap<i32, ItemId>,
    changed: HashSet<i32>,
}

impl ResettableLocalRegs {
    /// Seeds registers (Java ctor).
    #[must_use]
    pub fn new(reserved: i32, max_regs: i32) -> Self {
        let count = reserved.max(max_regs);
        let mut map: FastHashMap<i32, ItemId> = fast_hash_map();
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

    fn initial_value(reg: i32, reserved: i32) -> ItemId {
        if reg < reserved {
            alloc_current(Box::new(NotCompileTimeItem::new(
                None,
                None,
                Some(alloc_current(Box::new(UndefinedAvm2Item::new(None, None)))),
            )))
        } else {
            alloc_current(Box::new(UndefinedAvm2Item::new(None, None)))
        }
    }

    /// Recorded put (Java `put` override).
    pub fn put(&mut self, reg: i32, value: ItemId) {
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
    pub fn map_mut(&mut self) -> &mut FastHashMap<i32, ItemId> {
        &mut self.map
    }

    /// Register value id (Java map get; arena form
    /// shares the slot instead of cloning it).
    #[must_use]
    pub fn get_id(&self, reg: i32) -> Option<ItemId> {
        self.map.get(&reg).copied()
    }
}

/// Push instruction for a compile-time item
/// (Java `makePush` + `AVM2ConstantPool.makePush`;
/// existing pool entries only — see module doc).
/// Pool vecs carry the dummy at index 0 (abc
/// parser), so `position()` is already the
/// 1-based operand (Java `indexOf` semantics,
/// AVM2ConstantPool.java `getDoubleId` :1114);
///  fixed a stray `+ 1` here.
#[must_use]
pub fn make_push(abc: &Abc, item_id: ItemId) -> Option<Avm2Instruction> {
    with_item(item_id, |item| make_integer_push(abc, item)).flatten()
}

fn make_integer_push(abc: &Abc, item: &GraphItem) -> Option<Avm2Instruction> {
    if let Some(int_item) = item.as_item::<IntegerValueAvm2Item>() {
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
    if let Some(double_item) = item.as_item::<DoubleValueAvm2Item>() {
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
    if let Some(string_item) = item.as_item::<StringAvm2Item>() {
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
    if item.as_item::<TrueItem>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushTrue, Vec::new()));
    }
    if item.as_item::<FalseItem>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushFalse, Vec::new()));
    }
    if item.as_item::<NullAvm2Item>().is_some() {
        return Some(Avm2Instruction::new_with_code(0, op::PushNull, Vec::new()));
    }
    if item.as_item::<UndefinedAvm2Item>().is_some() {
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
) -> LocalDataParts {
    let mut ld = LocalDataParts::create(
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
    install_shared_hooks(&mut ld.shared);
    ld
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
    let code_rc = Rc::new(code.dup());
    remove_obfuscation_ifs(RemoveObfuscationIfsInputs {
        code,
        code_rc: &code_rc,
        body,
        abc,
        script_index,
        class_index,
        is_static,
        inline_ins: &[],
    });
    remove_zero_jumps(code, body);
    remove_null_pushes(code, body);
}
