// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `OffsetUpdater` plus the `AVM2Code`
//! offset-shifting methods (`updateOffsets`,
//! byte-count updates, `fixJumps`,
//! `checkValidOffsets`).
//!
//! Documented deviations:
//! - The port updater trait is infallible; Java's
//!   `ConvertException` catch in `updateOffsets`
//!   (wrapping updater failures for `IfTypeIns`) is
//!   therefore inert.
//! - Exception offsets are `u32` in the in-tree ABC
//!   model (Java `int`); a negative updater result
//!   saturates to `u32::MAX` instead of wrapping.
//! - `fixJumps` scans immutably first, then marks,
//!   then removes. Java runs the identity updater
//!   through `updateOffsets` (which cannot borrow
//!   `&mut self` in the port while the updater reads
//!   `adr2posNoEx`); the collected addresses and end
//!   state are identical. The Java warning log on
//!   found invalid jumps is skipped (no logging
//!   port). Exception offsets are still fed through
//!   the scan with address `-1` exactly as Java's
//!   `updateOffsets` does; those entries resolve to
//!   position `-1` and are skipped, as upstream.
//! - `checkValidOffsets` returns `Result` instead of
//!   throwing; it performs the same address/target
//!   validations `adr2pos` performed inside the
//!   Java updater (error precedence may differ when
//!   several offsets are invalid at once).
//! - `updateInstructionByteCountByAddr` cannot call
//!   Java's `body.setModified()` (no port
//!   equivalent); unobservable in the port.

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::convert_exception::ConvertException;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph_source_item::GraphSourceItem;

use super::Avm2Code;

/// Offset updater (Java `OffsetUpdater` interface).
pub trait OffsetUpdater {
    /// Updates an instruction offset (Java
    /// `updateInstructionOffset`).
    fn update_instruction_offset(&self, address: i64) -> i64;

    /// Updates a jump operand offset (Java
    /// `updateOperandOffset`).
    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32;
}

/// Java inline `OffsetUpdater` in
/// `updateInstructionByteCountByAddr`.
struct ByteCountUpdater {
    instruction_address: i64,
    byte_delta: i32,
}

impl OffsetUpdater for ByteCountUpdater {
    fn update_instruction_offset(&self, address: i64) -> i64 {
        if address > self.instruction_address {
            address + i64::from(self.byte_delta)
        } else {
            address
        }
    }

    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32 {
        if target_address > self.instruction_address && ins_addr <= self.instruction_address {
            offset + self.byte_delta
        } else if target_address <= self.instruction_address && ins_addr > self.instruction_address
        {
            offset - self.byte_delta
        } else {
            offset
        }
    }
}

impl Avm2Code {
    /// Java `updateOffsets`.
    pub fn update_offsets(&mut self, updater: &dyn OffsetUpdater, body: Option<&mut MethodBody>) {
        for ins in &mut self.code {
            let address = ins.get_address();
            if ins.definition.code == avm2_instructions::LookupSwitch {
                for k in (0..ins.operands.len()).filter(|k| *k != 1) {
                    let target = address + i64::from(ins.operands[k]);
                    ins.operands[k] =
                        updater.update_operand_offset(address, target, ins.operands[k]);
                }
            } else if ins.definition.if_type {
                let target = ins.get_target_address();
                if let Some(first) = ins.operands.first_mut() {
                    *first = updater.update_operand_offset(address, target, *first);
                }
            }
            let new_address = updater.update_instruction_offset(address);
            ins.set_address(new_address);
        }
        if let Some(body) = body {
            for exception in &mut body.exceptions {
                let start = updater.update_operand_offset(
                    -1,
                    i64::from(exception.from_offset),
                    i32::try_from(exception.from_offset).unwrap_or(i32::MAX),
                );
                exception.from_offset = u32::try_from(start).unwrap_or(u32::MAX);
                let end = updater.update_operand_offset(
                    -1,
                    i64::from(exception.to_offset),
                    i32::try_from(exception.to_offset).unwrap_or(i32::MAX),
                );
                exception.to_offset = u32::try_from(end).unwrap_or(u32::MAX);
                let target = updater.update_operand_offset(
                    -1,
                    i64::from(exception.target_offset),
                    i32::try_from(exception.target_offset).unwrap_or(i32::MAX),
                );
                exception.target_offset = u32::try_from(target).unwrap_or(u32::MAX);
            }
        }
    }

    /// Java `updateInstructionByteCountByAddr`.
    pub fn update_instruction_byte_count_by_addr(
        &mut self,
        instruction_address: i64,
        byte_delta: i32,
        body: Option<&mut MethodBody>,
    ) {
        if byte_delta == 0 {
            return;
        }
        let updater = ByteCountUpdater {
            instruction_address,
            byte_delta,
        };
        self.update_offsets(&updater, body);
    }

    /// Java `updateInstructionByteCount` (panics out
    /// of range, like Java's `IndexOutOfBoundsException`).
    pub fn update_instruction_byte_count(
        &mut self,
        pos: i32,
        byte_delta: i32,
        body: Option<&mut MethodBody>,
    ) {
        let Some(ins) = usize::try_from(pos)
            .ok()
            .and_then(|index| self.code.get(index))
        else {
            panic!("instruction position {pos} out of range");
        };
        let address = ins.get_address();
        self.update_instruction_byte_count_by_addr(address, byte_delta, body);
    }

    /// Java `fixJumps` (warning log skipped — see
    /// module doc).
    pub fn fix_jumps(&mut self, _path: &str, body: Option<&mut MethodBody>) {
        if self.code.is_empty() {
            return;
        }
        let end_offset = self.get_end_offset();
        let is_invalid =
            |target: i64| target > end_offset || target < 0 || self.adr2pos_no_ex(target) < 0;
        let mut ins_addr_to_remove: Vec<i64> = Vec::new();
        for ins in &self.code {
            if ins.definition.code == avm2_instructions::LookupSwitch {
                for (k, operand) in ins.operands.iter().enumerate() {
                    if k == 1 {
                        continue;
                    }
                    let target = ins.get_address() + i64::from(*operand);
                    if is_invalid(target) {
                        ins_addr_to_remove.push(ins.get_address());
                    }
                }
            } else if ins.definition.if_type {
                let target = ins.get_target_address();
                if is_invalid(target) {
                    ins_addr_to_remove.push(ins.get_address());
                }
            }
        }
        if let Some(body_ref) = &body {
            for exception in &body_ref.exceptions {
                for target in [
                    i64::from(exception.from_offset),
                    i64::from(exception.to_offset),
                    i64::from(exception.target_offset),
                ] {
                    if is_invalid(target) {
                        ins_addr_to_remove.push(-1);
                    }
                }
            }
        }
        let mut some_ignored = false;
        for ins_addr in &ins_addr_to_remove {
            let pos = self.adr2pos_no_ex(*ins_addr);
            if pos > -1
                && let Some(ins) = usize::try_from(pos)
                    .ok()
                    .and_then(|index| self.code.get_mut(index))
            {
                ins.set_ignored(true, 0);
                some_ignored = true;
            }
        }
        let _ = some_ignored;
        self.remove_ignored(body);
    }

    /// Java `checkValidOffsets`.
    pub fn check_valid_offsets(&self, body: Option<&MethodBody>) -> Result<(), ConvertException> {
        for ins in &self.code {
            self.adr2pos(ins.get_address())?;
            if ins.definition.code == avm2_instructions::LookupSwitch {
                for (k, operand) in ins.operands.iter().enumerate() {
                    if k == 1 {
                        continue;
                    }
                    self.adr2pos(ins.get_address() + i64::from(*operand))?;
                }
            } else if ins.definition.if_type {
                self.adr2pos(ins.get_target_address())?;
            }
        }
        if let Some(body) = body {
            for exception in &body.exceptions {
                self.adr2pos(i64::from(exception.from_offset))?;
                self.adr2pos(i64::from(exception.to_offset))?;
                self.adr2pos(i64::from(exception.target_offset))?;
            }
        }
        Ok(())
    }
}
