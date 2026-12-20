// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `AVM2Code(ABCInputStream, MethodBody)`
//! decoding constructor: reachable-address walk over
//! the method code bytes (jumps first, lookupswitches
//! deferred, unreachable tails last with jump
//! operands zeroed). The Java dump-tree bookkeeping
//! has no port equivalent and is skipped (documented).

use std::collections::VecDeque;
use std::rc::Rc;

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    OPT_S8, OPT_S16, OPT_S24, OPT_U8, OPT_U30,
};
use crate::flash::abc::avm2::instructions::instruction_set_at;

use super::Avm2Code;
use crate::graph::fast_hasher::{FastBuildHasher, fast_hash_map};

/// Byte reader over method code (Java `ABCInputStream`
/// seek/position/available surface used by the ctor).
struct CodeReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl CodeReader<'_> {
    fn available(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn read_u8(&mut self) -> Option<i32> {
        let byte = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(i32::from(byte))
    }

    fn read_u30(&mut self) -> Option<i32> {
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

    fn read_s24(&mut self) -> Option<i32> {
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

impl Avm2Code {
    /// Decodes method code from bytes (Java
    /// `AVM2Code(ABCInputStream, MethodBody)` ctor;
    /// `start_pos` is the stream position of the code
    /// start, 0 for a standalone code slice).
    #[must_use]
    pub fn from_code_bytes(bytes: &[u8], body: Option<&MethodBody>) -> Self {
        Self::from_code_bytes_at(bytes, 0, body)
    }

    /// Decodes with an explicit stream start position.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "faithful port of the Java reachable-address decode walk; Java (short)/(byte) casts truncate the U30 operands"
    )]
    pub fn from_code_bytes_at(bytes: &[u8], start_pos: i64, body: Option<&MethodBody>) -> Self {
        // codeMap: position -> instruction (shared Rc per instruction)
        let nop_definition = || {
            instruction_set_at(avm2_instructions::Nop)
                .cloned()
                .unwrap_or_else(|| {
                    crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition::unknown(
                        avm2_instructions::Nop,
                    )
                })
        };
        // Decoded instructions only: positions not present are the
        // Java prefill's per-byte Nop (materialised at the final
        // pass), avoiding one Rc allocation per code byte.
        let mut code_map: std::collections::HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher> =
            fast_hash_map();
        let available_bytes = i64::try_from(bytes.len()).unwrap_or(0);
        let is_nop =
            |pos: i64,
             map: &std::collections::HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher>|
             -> bool {
                map.get(&pos)
                    .is_none_or(|ins| ins.definition.code == avm2_instructions::Nop)
            };

        let mut addresses: VecDeque<i64> = VecDeque::new();
        addresses.push_back(start_pos);
        if let Some(body) = body {
            for exception in &body.exceptions {
                addresses.push_back(i64::from(exception.target_offset));
            }
        }
        let mut un_addresses: VecDeque<i64> = VecDeque::new();
        let mut switch_addresses: VecDeque<i64> = VecDeque::new();
        let mut reader = CodeReader { bytes, pos: 0 };

        'loopaddr: while !addresses.is_empty()
            || !switch_addresses.is_empty()
            || !un_addresses.is_empty()
        {
            let (address, mut is_switch, handle_jumps) =
                if let Some(address) = addresses.pop_front() {
                    (address, false, true)
                } else if let Some(address) = switch_addresses.pop_front() {
                    (address, true, true)
                } else {
                    (un_addresses.pop_front().unwrap_or(start_pos), false, false)
                };
            if address < start_pos {
                continue;
            }
            let rel = usize::try_from(address - start_pos).unwrap_or(usize::MAX);
            if rel > bytes.len() {
                continue;
            }
            reader.pos = rel;
            while reader.available() > 0 {
                let start_offset = start_pos + i64::try_from(reader.pos).unwrap_or(0);
                if code_map.contains_key(&start_offset) && !is_nop(start_offset, &code_map) {
                    continue 'loopaddr;
                }
                let Some(instruction_code) = reader.read_u8() else {
                    break;
                };
                let Some(instr) = instruction_set_at(instruction_code).cloned() else {
                    break;
                };
                if instruction_code == avm2_instructions::LookupSwitch {
                    if !is_switch {
                        switch_addresses.push_back(start_offset);
                        continue 'loopaddr;
                    }
                    is_switch = false;
                }
                let mut actual_operands: Vec<i32> = Vec::new();
                let mut lookup_operands: Option<Vec<i32>> = None;
                if instruction_code == avm2_instructions::LookupSwitch {
                    let Some(first_operand) = reader.read_s24() else {
                        break;
                    };
                    let Some(case_count) = reader.read_u30() else {
                        break;
                    };
                    let after_case_pos = start_pos
                        + i64::try_from(reader.pos).unwrap_or(0)
                        + 3 * (i64::from(case_count) + 1);
                    // Java checks `afterCasePos > totalBytes`
                    // after the occupied-position scan
                    // (AVM2Code.java:1225-1239); the port
                    // checks it first. The verdict is the
                    // same boolean OR, but a garbage
                    // case_count (untrusted u30) makes the
                    // scan walk ~3*case_count positions
                    // through the hash map — effectively a
                    // hang (corpus body). With the
                    // bound first, the scan only runs when
                    // after_case_pos <= total_bytes, i.e.
                    // bounded by the actual code length.
                    let total_bytes = start_pos
                        + i64::try_from(reader.pos).unwrap_or(0)
                        + i64::try_from(reader.available()).unwrap_or(0);
                    let mut invalid_switch = after_case_pos > total_bytes;
                    if !invalid_switch {
                        let mut a = start_offset;
                        while a < after_case_pos {
                            if code_map.contains_key(&a) && !is_nop(a, &code_map) {
                                invalid_switch = true;
                                break;
                            }
                            a += 1;
                        }
                    }
                    if invalid_switch {
                        continue 'loopaddr;
                    }
                    actual_operands = vec![0; usize::try_from(case_count).unwrap_or(0) + 3];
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
                        break;
                    }
                    lookup_operands = Some(actual_operands.clone());
                } else if !instr.operands.is_empty() {
                    actual_operands = vec![0; instr.operands.len()];
                    let mut read_ok = true;
                    for (op_index, operand_kind) in instr.operands.iter().enumerate() {
                        let value = match operand_kind & 0xff00 {
                            OPT_U30 => reader.read_u30(),
                            OPT_S16 => reader
                                .read_u30()
                                .map(|v| i32::from((v as u16).cast_signed())),
                            OPT_U8 => reader.read_u8(),
                            OPT_S8 => reader.read_u8().map(|v| i32::from((v as u8).cast_signed())),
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
                        break;
                    }
                }
                let end_offset = start_pos + i64::try_from(reader.pos).unwrap_or(0);
                // Has-room check over the instruction span.
                let mut has_room = true;
                let mut p = start_offset;
                while p < end_offset {
                    if code_map.contains_key(&p) && !is_nop(p, &code_map) {
                        has_room = false;
                    }
                    p += 1;
                }
                if !has_room {
                    continue 'loopaddr;
                }
                // Jump-operand zeroing for unreachable tails
                // (Java mutates the shared operand array).
                if instr.if_type && !handle_jumps && !actual_operands.is_empty() {
                    actual_operands[0] = 0;
                }
                let is_jump = instruction_code == avm2_instructions::Jump;
                if is_jump && !handle_jumps && !actual_operands.is_empty() {
                    actual_operands[0] = 0;
                }
                let is_lookup = instruction_code == avm2_instructions::LookupSwitch;
                if is_lookup
                    && !handle_jumps
                    && let Some(ops) = &mut lookup_operands
                {
                    let swlen = i32::try_from(end_offset - start_offset).unwrap_or(0);
                    ops[0] = swlen;
                    for operand in ops.iter_mut().skip(2) {
                        *operand = swlen;
                    }
                }
                let stored_operands = if is_lookup {
                    lookup_operands.clone().unwrap_or_default()
                } else {
                    actual_operands.clone()
                };
                let ai = Rc::new(Avm2Instruction::new(
                    start_offset,
                    instr.clone(),
                    stored_operands,
                ));
                for pos in start_offset..end_offset {
                    code_map.insert(pos, ai.clone());
                }
                if instr.if_type && handle_jumps && !actual_operands.is_empty() {
                    addresses.push_back(end_offset + i64::from(actual_operands[0]));
                }
                if is_jump && handle_jumps {
                    addresses.push_back(end_offset + i64::from(actual_operands[0]));
                    un_addresses.push_back(end_offset);
                    continue 'loopaddr;
                }
                if instr.is_exit_instruction && handle_jumps {
                    un_addresses.push_back(end_offset);
                    continue 'loopaddr;
                }
                if is_lookup
                    && handle_jumps
                    && let Some(ops) = &lookup_operands
                {
                    addresses.push_back(start_offset + i64::from(ops[0]));
                    for operand in ops.iter().skip(2) {
                        addresses.push_back(start_offset + i64::from(*operand));
                    }
                    un_addresses.push_back(end_offset);
                    continue 'loopaddr;
                }
            }
        }

        let mut code: Vec<Avm2Instruction> = Vec::new();
        let mut prev: Option<Rc<Avm2Instruction>> = None;
        for i in 0..available_bytes {
            let Some(ins) = code_map.get(&i) else {
                code.push(Avm2Instruction::new(i, nop_definition(), Vec::new()));
                prev = None;
                continue;
            };
            let same = prev.as_ref().is_some_and(|prev| Rc::ptr_eq(prev, ins));
            if !same {
                code.push((**ins).clone());
            }
            prev = Some(ins.clone());
        }
        Self {
            code,
            to_source_count: 0,
        }
    }
}
