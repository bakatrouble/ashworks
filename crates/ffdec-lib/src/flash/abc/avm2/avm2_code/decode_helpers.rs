// SPDX-License-Identifier: LGPL-3.0-or-later
//! Decode helpers of `AVM2Code` (split for the
//! layout limit).

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    OPT_S8, OPT_S16, OPT_S24, OPT_U8, OPT_U30,
};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::numconv::wrap_u8_i32;

/// Byte reader over method code (Java `ABCInputStream`
/// seek/position/available surface used by the ctor).
pub(super) struct CodeReader<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) pos: usize,
}

impl CodeReader<'_> {
    pub(super) fn available(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    pub(super) fn read_u8(&mut self) -> Option<i32> {
        let byte = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(i32::from(byte))
    }

    pub(super) fn read_u30(&mut self) -> Option<i32> {
        let mut result: i32 = 0;
        let mut shift: u32 = 0;
        loop {
            let byte = *self.bytes.get(self.pos)?;
            self.pos += 1;
            result |= i32::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 || shift >= 35 {
                break;
            }
        }
        Some(result)
    }

    pub(super) fn read_s24(&mut self) -> Option<i32> {
        let b0 = *self.bytes.get(self.pos)?;
        let b1 = *self.bytes.get(self.pos + 1)?;
        let b2 = *self.bytes.get(self.pos + 2)?;
        self.pos += 3;
        let raw = i32::from(b0) | (i32::from(b1) << 8) | (i32::from(b2) << 16);
        Some(if raw & 0x0080_0000 != 0 {
            raw - 0x0100_0000
        } else {
            raw
        })
    }
}

/// Next-address pop of the decode loop; `None` skips
/// the address (before start or past the code bytes).
pub(super) fn decode_next_address(
    addresses: &mut VecDeque<i64>,
    switch_addresses: &mut VecDeque<i64>,
    un_addresses: &mut VecDeque<i64>,
    start_pos: i64,
    bytes_len: usize,
) -> Option<(i64, bool, bool)> {
    let (address, is_switch, handle_jumps) = if let Some(address) = addresses.pop_front() {
        (address, false, true)
    } else if let Some(address) = switch_addresses.pop_front() {
        (address, true, true)
    } else {
        (un_addresses.pop_front().unwrap_or(start_pos), false, false)
    };
    if address < start_pos {
        return None;
    }
    let rel = usize::try_from(address - start_pos).unwrap_or(usize::MAX);
    if rel > bytes_len {
        return None;
    }
    Some((address, is_switch, handle_jumps))
}

/// Outcome of [`decode_lookup_operands`].
pub(super) enum LookupDecode {
    Operands(Vec<i32>),
    InvalidSwitch,
    BreakInner,
}

/// LookupSwitch operand decode.
pub(super) fn decode_lookup_operands(
    reader: &mut CodeReader<'_>,
    start_offset: i64,
    start_pos: i64,
    code_map: &HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher>,
) -> LookupDecode {
    let Some(first_operand) = reader.read_s24() else {
        return LookupDecode::BreakInner;
    };
    let Some(case_count) = reader.read_u30() else {
        return LookupDecode::BreakInner;
    };
    let after_case_pos =
        start_pos + i64::try_from(reader.pos).unwrap_or(0) + 3 * (i64::from(case_count) + 1);
    // Java checks `afterCasePos > totalBytes` after the
    // occupied-position scan (AVM2Code.java:1225-1239);
    // the port checks it first. The verdict is the same
    // boolean OR, but a garbage case_count (untrusted
    // u30) makes the scan walk ~3*case_count positions
    // through the hash map — effectively a hang (corpus
    // body). With the bound first, the scan only runs
    // when after_case_pos <= total_bytes, i.e. bounded
    // by the actual code length.
    let total_bytes = start_pos
        + i64::try_from(reader.pos).unwrap_or(0)
        + i64::try_from(reader.available()).unwrap_or(0);
    let mut invalid_switch = after_case_pos > total_bytes;
    if !invalid_switch {
        let mut a = start_offset;
        while a < after_case_pos {
            if code_map
                .get(&a)
                .is_some_and(|ins| ins.definition.code != avm2_instructions::Nop)
            {
                invalid_switch = true;
                break;
            }
            a += 1;
        }
    }
    if invalid_switch {
        return LookupDecode::InvalidSwitch;
    }
    let mut actual_operands = vec![0; usize::try_from(case_count).unwrap_or(0) + 3];
    actual_operands[0] = first_operand;
    actual_operands[1] = case_count;
    let mut read_ok = true;
    for c in 0..=case_count {
        if let Some(value) = reader.read_s24() {
            actual_operands[usize::try_from(c).unwrap_or(0) + 2] = value;
        } else {
            read_ok = false;
            break;
        }
    }
    if !read_ok {
        return LookupDecode::BreakInner;
    }
    LookupDecode::Operands(actual_operands)
}

/// Regular operand decode.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "(short)/(byte) casts truncate the U30 operands"
)]
pub(super) fn decode_regular_operands(
    reader: &mut CodeReader<'_>,
    instr: &InstructionDefinition,
) -> Option<Vec<i32>> {
    let mut actual_operands = vec![0; instr.operands.len()];
    let mut read_ok = true;
    for (op_index, operand_kind) in instr.operands.iter().enumerate() {
        let value = match operand_kind & 0xff00 {
            OPT_U30 => reader.read_u30(),
            OPT_S16 => reader
                .read_u30()
                .map(|v| i32::from((v as u16).cast_signed())),
            OPT_U8 => reader.read_u8(),
            OPT_S8 => reader
                .read_u8()
                .map(|v| i32::from((wrap_u8_i32(v)).cast_signed())),
            OPT_S24 => reader.read_s24(),
            _ => Some(0),
        };
        if let Some(value) = value {
            actual_operands[op_index] = value;
        } else {
            read_ok = false;
            break;
        }
    }
    if !read_ok {
        return None;
    }
    Some(actual_operands)
}

/// Outcome of [`decode_store`].
pub(super) enum DecodeStoreOutcome {
    NextInner,
    NextAddress,
}

/// Shared state of [`decode_store`].
pub(super) struct DecodeStoreWalk<'a> {
    pub(super) code_map: &'a mut HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher>,
    pub(super) addresses: &'a mut VecDeque<i64>,
    pub(super) un_addresses: &'a mut VecDeque<i64>,
    pub(super) actual_operands: &'a mut Vec<i32>,
    pub(super) lookup_operands: &'a mut Option<Vec<i32>>,
    pub(super) start_offset: i64,
    pub(super) end_offset: i64,
    pub(super) handle_jumps: bool,
}

/// Instruction store/jump recording of the decode loop.
pub(super) fn decode_store(
    walk: &mut DecodeStoreWalk,
    instr: &InstructionDefinition,
    instruction_code: i32,
) -> DecodeStoreOutcome {
    let start_offset = walk.start_offset;
    let end_offset = walk.end_offset;
    // Has-room check over the instruction span.
    let mut has_room = true;
    let mut p = start_offset;
    while p < end_offset {
        if walk
            .code_map
            .get(&p)
            .is_some_and(|ins| ins.definition.code != avm2_instructions::Nop)
        {
            has_room = false;
        }
        p += 1;
    }
    if !has_room {
        return DecodeStoreOutcome::NextAddress;
    }
    // Jump-operand zeroing for unreachable tails
    // (Java mutates the shared operand array).
    if instr.if_type && !walk.handle_jumps && !walk.actual_operands.is_empty() {
        walk.actual_operands[0] = 0;
    }
    let is_jump = instruction_code == avm2_instructions::Jump;
    if is_jump && !walk.handle_jumps && !walk.actual_operands.is_empty() {
        walk.actual_operands[0] = 0;
    }
    let is_lookup = instruction_code == avm2_instructions::LookupSwitch;
    if is_lookup
        && !walk.handle_jumps
        && let Some(ops) = walk.lookup_operands.as_mut()
    {
        let swlen = i32::try_from(end_offset - start_offset).unwrap_or(0);
        ops[0] = swlen;
        for operand in ops.iter_mut().skip(2) {
            *operand = swlen;
        }
    }
    let stored_operands = if is_lookup {
        walk.lookup_operands.clone().unwrap_or_default()
    } else {
        walk.actual_operands.clone()
    };
    let ai = Rc::new(Avm2Instruction::new(
        start_offset,
        instr.clone(),
        stored_operands,
    ));
    for pos in start_offset..end_offset {
        walk.code_map.insert(pos, ai.clone());
    }
    if instr.if_type && walk.handle_jumps && !walk.actual_operands.is_empty() {
        walk.addresses
            .push_back(end_offset + i64::from(walk.actual_operands[0]));
    }
    if is_jump && walk.handle_jumps {
        walk.addresses
            .push_back(end_offset + i64::from(walk.actual_operands[0]));
        walk.un_addresses.push_back(end_offset);
        return DecodeStoreOutcome::NextAddress;
    }
    if instr.is_exit_instruction && walk.handle_jumps {
        walk.un_addresses.push_back(end_offset);
        return DecodeStoreOutcome::NextAddress;
    }
    if is_lookup
        && walk.handle_jumps
        && let Some(ops) = &walk.lookup_operands
    {
        walk.addresses.push_back(start_offset + i64::from(ops[0]));
        for operand in ops.iter().skip(2) {
            walk.addresses.push_back(start_offset + i64::from(*operand));
        }
        walk.un_addresses.push_back(end_offset);
        return DecodeStoreOutcome::NextAddress;
    }
    DecodeStoreOutcome::NextInner
}

/// Final Nop-materialization pass of the decode ctor.
pub(super) fn decode_materialize(
    code_map: &HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher>,
    available_bytes: i64,
    nop_def: &InstructionDefinition,
) -> Vec<Avm2Instruction> {
    let mut code: Vec<Avm2Instruction> = Vec::new();
    let mut prev: Option<Rc<Avm2Instruction>> = None;
    for i in 0..available_bytes {
        let Some(ins) = code_map.get(&i) else {
            code.push(Avm2Instruction::new(i, nop_def.clone(), Vec::new()));
            prev = None;
            continue;
        };
        let same = prev.as_ref().is_some_and(|prev| Rc::ptr_eq(prev, ins));
        if !same {
            code.push((**ins).dup());
        }
        prev = Some(ins.clone());
    }
    code
}
