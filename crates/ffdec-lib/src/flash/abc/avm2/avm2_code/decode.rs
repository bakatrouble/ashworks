// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `AVM2Code(ABCInputStream, MethodBody)`
//! decoding constructor: reachable-address walk over
//! the method code bytes (jumps first, lookupswitches
//! deferred, unreachable tails last with jump
//! operands zeroed). The Java dump-tree bookkeeping
//! has no port equivalent and is skipped (documented).

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::instruction_set_at;

use super::Avm2Code;
use super::byte_code_reader::{
    CodeReader, DecodeStoreOutcome, DecodeStoreWalk, LookupDecode, decode_lookup_operands,
    decode_materialize, decode_next_address, decode_regular_operands, decode_store,
};
use crate::flash::abc::avm2::instructions::instruction_definition::InstructionDefinition;
use crate::graph::fast_hasher::{FastBuildHasher, fast_hash_map};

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
    pub fn from_code_bytes_at(bytes: &[u8], start_pos: i64, body: Option<&MethodBody>) -> Self {
        // codeMap: position -> instruction (shared Rc per instruction)
        let nop_definition = || {
            instruction_set_at(avm2_instructions::Nop)
                .cloned()
                .unwrap_or_else(|| InstructionDefinition::unknown(avm2_instructions::Nop))
        };
        // Decoded instructions only: positions not present are the
        // Java prefill's per-byte Nop (materialised at the final
        // pass), avoiding one Rc allocation per code byte.
        let mut code_map: HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher> = fast_hash_map();
        let available_bytes = i64::try_from(bytes.len()).unwrap_or(0);
        let is_nop = |pos: i64, map: &HashMap<i64, Rc<Avm2Instruction>, FastBuildHasher>| -> bool {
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
            let Some((address, mut is_switch, handle_jumps)) = decode_next_address(
                &mut addresses,
                &mut switch_addresses,
                &mut un_addresses,
                start_pos,
                bytes.len(),
            ) else {
                continue;
            };
            reader.pos = usize::try_from(address - start_pos).unwrap_or(usize::MAX);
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
                    match decode_lookup_operands(&mut reader, start_offset, start_pos, &code_map) {
                        LookupDecode::Operands(ops) => {
                            actual_operands.clone_from(&ops);
                            lookup_operands = Some(ops);
                        }
                        LookupDecode::InvalidSwitch => continue 'loopaddr,
                        LookupDecode::BreakInner => break,
                    }
                } else if !instr.operands.is_empty() {
                    let Some(operands) = decode_regular_operands(&mut reader, &instr) else {
                        break;
                    };
                    actual_operands = operands;
                }
                let end_offset = start_pos + i64::try_from(reader.pos).unwrap_or(0);
                let mut store_walk = DecodeStoreWalk {
                    code_map: &mut code_map,
                    addresses: &mut addresses,
                    un_addresses: &mut un_addresses,
                    actual_operands: &mut actual_operands,
                    lookup_operands: &mut lookup_operands,
                    start_offset,
                    end_offset,
                    handle_jumps,
                };
                match decode_store(&mut store_walk, &instr, instruction_code) {
                    DecodeStoreOutcome::NextAddress => continue 'loopaddr,
                    DecodeStoreOutcome::NextInner => {}
                }
            }
        }

        let code = decode_materialize(&code_map, available_bytes, &nop_definition());
        Self {
            code,
            to_source_count: 0,
        }
    }
}
