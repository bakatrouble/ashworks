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
use crate::graph::model::local_data::LocalDataParts;
use crate::ir::ExprRef;

use super::super::ResettableLocalRegs;
use super::super::replacements::InstructionReplacements;

/// Arguments for [`super::execute_instructions`].
pub struct ExecuteInstructionsArgs<'b, 'a> {
    pub replacements: &'a mut InstructionReplacements<'b>,
    pub important_offsets: &'a mut Option<HashSet<i64>>,
    pub static_regs: &'a mut FastHashMap<i32, ItemId>,
    pub static_reg_ir: &'a mut HashMap<i32, ExprRef>,
    pub body: &'a mut MethodBody,
    pub abc: &'a Rc<Abc>,
    pub local_data: &'a mut LocalDataParts,
    pub registers: &'a mut ResettableLocalRegs,
    pub start: usize,
    pub code_rc: &'a Rc<Avm2Code>,
    pub inline_ins: &'a [Avm2Instruction],
    pub jump_targets: &'a [i32],
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
}
