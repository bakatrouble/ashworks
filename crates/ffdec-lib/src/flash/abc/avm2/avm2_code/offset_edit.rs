// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `AVM2Code` instruction-editing methods
//! (`removeInstruction`, `replaceInstruction`,
//! `insertInstruction`, `markVirtualAddresses`).
//! All edits go through `update_offsets` with the
//! same anonymous updaters Java writes inline
//! (module-level structs here).
//!
//! Documented deviations: out-of-range positions
//! panic (Java `IndexOutOfBoundsException`, matching
//! the port's graph-source precedent). The commented
//! `checkValidOffsets` calls at the end of the Java
//! methods are not invoked upstream either.

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::graph::graph_source_item::GraphSourceItem;

use super::Avm2Code;
use super::offset_updater::OffsetUpdater;

/// Java inline `OffsetUpdater` in `removeInstruction`.
struct RemoveUpdater {
    rem_offset: i64,
    byte_count: i32,
}

impl OffsetUpdater for RemoveUpdater {
    fn update_instruction_offset(&self, address: i64) -> i64 {
        if address > self.rem_offset {
            address - i64::from(self.byte_count)
        } else {
            address
        }
    }

    fn update_operand_offset(
        &self,
        jump_ins_addr: i64,
        jump_target_addr: i64,
        jump_offset: i32,
    ) -> i32 {
        // a:jump d: / b: / c:X / d:
        if jump_target_addr > self.rem_offset && jump_ins_addr < self.rem_offset {
            return jump_offset - self.byte_count;
        }
        // a:X1 / b:X2 / c: / d:jump a:
        if jump_target_addr <= self.rem_offset && jump_ins_addr > self.rem_offset {
            return jump_offset + self.byte_count;
        }
        jump_offset
    }
}

/// Java inline `OffsetUpdater` in `replaceInstruction`.
struct ReplaceUpdater {
    address: i64,
    byte_delta: i32,
}

impl OffsetUpdater for ReplaceUpdater {
    fn update_instruction_offset(&self, address: i64) -> i64 {
        if address > self.address {
            address + i64::from(self.byte_delta)
        } else {
            address
        }
    }

    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32 {
        if target_address > self.address && ins_addr <= self.address {
            offset + self.byte_delta
        } else if target_address <= self.address && ins_addr > self.address {
            offset - self.byte_delta
        } else {
            offset
        }
    }
}

/// Java inline `OffsetUpdater` in `insertInstruction`.
struct InsertUpdater {
    x: i64,
    byte_count: i32,
    map_offsets_after_ins: bool,
}

impl OffsetUpdater for InsertUpdater {
    fn update_instruction_offset(&self, offset: i64) -> i64 {
        if offset >= self.x {
            offset + i64::from(self.byte_count)
        } else {
            offset
        }
    }

    fn update_operand_offset(&self, j: i64, t: i64, offset_jt: i32) -> i32 {
        // j:jump t: / n: / n: / x:# / t:
        if ((t > self.x) || (self.map_offsets_after_ins && t == self.x)) && j < self.x {
            return offset_jt + self.byte_count;
        }
        // t: / x:# / n: / n: / j:jump t:
        if ((t < self.x) || (self.map_offsets_after_ins && t == self.x)) && j > self.x {
            return offset_jt - self.byte_count;
        }
        // t: / n: / n: / j:x: (jump t:)
        if j == self.x && t < self.x {
            return offset_jt - self.byte_count;
        }
        offset_jt
    }
}

impl Avm2Code {
    /// Java `removeInstruction` (panics out of
    /// range, like Java's `IndexOutOfBoundsException`).
    pub fn remove_instruction(&mut self, pos: i32, body: Option<&mut MethodBody>) {
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        assert!(
            pos >= 0 && pos < size,
            "instruction position {pos} out of range"
        );
        let index = usize::try_from(pos).unwrap_or(0);
        let rem_offset = self.code[index].get_address();
        let byte_count = self.code[index].get_bytes_length();
        let updater = RemoveUpdater {
            rem_offset,
            byte_count,
        };
        self.update_offsets(&updater, body);
        self.code.remove(index);
    }

    /// Java `replaceInstruction`. If the new
    /// instruction is a jump, its offset operand
    /// must be handled by the caller (Java note).
    pub fn replace_instruction(
        &mut self,
        pos: i32,
        instruction: Avm2Instruction,
        body: Option<&mut MethodBody>,
    ) {
        let index = usize::try_from(pos)
            .ok()
            .filter(|index| *index < self.code.len());
        let Some(index) = index else {
            panic!("instruction position {pos} out of range");
        };
        let old_instruction = &self.code[index];
        let old_address = old_instruction.get_address();
        let old_byte_count = old_instruction.get_bytes_length();
        let mut instruction = instruction;
        instruction.set_address(old_address);
        let new_byte_count = instruction.get_bytes_length();
        let byte_delta = new_byte_count - old_byte_count;
        if byte_delta != 0 {
            let updater = ReplaceUpdater {
                address: old_address,
                byte_delta,
            };
            self.update_offsets(&updater, body);
        }
        self.code[index] = instruction;
    }

    /// Java `insertInstruction(pos, instruction, body)`
    /// (jumps to `pos` target the new instruction).
    pub fn insert_instruction(
        &mut self,
        pos: i32,
        instruction: Avm2Instruction,
        body: Option<&mut MethodBody>,
    ) {
        self.insert_instruction_mapped(pos, instruction, false, body);
    }

    /// Java `insertInstruction(..., mapOffsetsAfterIns, ...)`.
    /// If the new instruction is a jump, its offset
    /// operand must be handled by the caller (Java note).
    pub fn insert_instruction_mapped(
        &mut self,
        pos: i32,
        instruction: Avm2Instruction,
        map_offsets_after_ins: bool,
        body: Option<&mut MethodBody>,
    ) {
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        let pos = pos.clamp(0, size);
        let index = usize::try_from(pos).unwrap_or(0);
        let byte_count = instruction.get_bytes_length();
        let mut instruction = instruction;
        if self.code.is_empty() {
            instruction.set_address(0);
        } else if pos == size {
            let last = &self.code[index - 1];
            let end = last.get_address() + i64::from(last.get_bytes_length());
            instruction.set_address(end);
        } else {
            let address = self.code[index].get_address();
            instruction.set_address(address);
        }
        let x = instruction.get_address();
        let updater = InsertUpdater {
            x,
            byte_count,
            map_offsets_after_ins,
        };
        self.update_offsets(&updater, body);
        instruction.set_address(x);
        self.code.insert(index, instruction);
    }

    /// Java `markVirtualAddresses`.
    pub fn mark_virtual_addresses(&self) {
        for ins in &self.code {
            ins.set_virtual_address(ins.get_address());
        }
    }
}
