// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `execute::execute_instructions` (split out for the
//! 400-line layout limit).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::item_arena::ItemId;
use crate::graph::model::local_data::LocalData;
use crate::ir::ExprRef;

use super::super::ResettableLocalRegs;
use super::super::replacements::InstructionReplacements;

/// Arguments for [`super::execute_instructions`].
pub struct ExecuteInstructionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11, 'a12> {
    pub replacements: &'a2 mut InstructionReplacements<'a1>,
    pub important_offsets: &'a3 mut Option<HashSet<i64>>,
    pub static_regs: &'a4 mut FastHashMap<i32, ItemId>,
    pub static_reg_ir: &'a5 mut HashMap<i32, ExprRef>,
    pub body: &'a6 mut MethodBody,
    pub abc: &'a7 Rc<Abc>,
    pub local_data: &'a8 mut LocalData,
    pub registers: &'a9 mut ResettableLocalRegs,
    pub start: usize,
    pub code_rc: &'a10 Rc<Avm2Code>,
    pub inline_ins: &'a11 [Avm2Instruction],
    pub jump_targets: &'a12 [i32],
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
}
