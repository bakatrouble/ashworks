// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.removeIgnored` /
//! `removeInstructions` (set and predicate forms)
//! including the `removeInstructionsInBatch`
//! single-offset-update fast path.
//!
//! Documented deviations:
//! - Java's `CancellableWorker.isInterrupted()`
//!   checks have no port equivalent and are skipped.
//! - The set overload matches instructions
//!   structurally (address + opcode + operands):
//!   port instructions are owned values, so Java
//!   identity-set membership has no exact analog
//!   (same proxy stance as the earlier slices).
//! - The batch updater's address lookups fall back
//!   to the insertion point's removed-byte count
//!   when an address is not an instruction boundary
//!   (Java would index `removedBefore` with the
//!   negative binary-search result). This only
//!   matters for malformed targets the batch
//!   validation already rejects for surviving
//!   instructions; exception offsets are validated
//!   the same way, so the fallback is defensive.

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::graph::graph_source_item::GraphSourceItem;

use super::Avm2Code;
use super::offset_updater::OffsetUpdater;

/// Java inline `OffsetUpdater` in
/// `removeInstructionsInBatch`.
struct BatchUpdater {
    addresses: Vec<i64>,
    removed_before: Vec<i32>,
    removed_flags: Vec<bool>,
}

impl BatchUpdater {
    fn shift(&self, original_address: i64) -> i32 {
        // updateOffsets uses -1 as the source
        // of exception offsets.
        if original_address == -1 {
            return 0;
        }
        match self.addresses.binary_search(&original_address) {
            Ok(index) | Err(index) => self.removed_before[index],
        }
    }
}

impl OffsetUpdater for BatchUpdater {
    fn update_instruction_offset(&self, original_address: i64) -> i64 {
        original_address - i64::from(self.shift(original_address))
    }

    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32 {
        // Targets of instructions that will
        // disappear cannot affect the surviving
        // code, and may not be boundaries.
        if ins_addr != -1
            && let Ok(index) = self.addresses.binary_search(&ins_addr)
            && self.removed_flags[index]
        {
            return offset;
        }
        offset + self.shift(ins_addr) - self.shift(target_address)
    }
}

impl Avm2Code {
    /// Java `removeIgnored`.
    pub fn remove_ignored(&mut self, body: Option<&mut MethodBody>) {
        self.remove_instructions_where(GraphSourceItem::is_ignored, body);
    }

    /// Java `removeInstructions(Set, body)` —
    /// structural match, see module doc.
    pub fn remove_instructions(
        &mut self,
        instructions: &[Avm2Instruction],
        body: Option<&mut MethodBody>,
    ) {
        self.remove_instructions_where(
            |ins| {
                instructions.iter().any(|candidate| {
                    candidate.get_address() == ins.get_address()
                        && candidate.definition.code == ins.definition.code
                        && candidate.operands == ins.operands
                })
            },
            body,
        );
    }

    /// Java private `removeInstructions(Predicate, body)`
    /// (the workhorse both public forms delegate).
    pub fn remove_instructions_where<F>(&mut self, remove: F, mut body: Option<&mut MethodBody>)
    where
        F: Fn(&Avm2Instruction) -> bool,
    {
        if self.remove_instructions_in_batch(&remove, body.as_deref_mut()) {
            return;
        }
        // Malformed addresses/targets: preserve the
        // original per-instruction offset handling.
        let mut i = 0usize;
        while i < self.code.len() {
            if remove(&self.code[i]) {
                let pos = i32::try_from(i).unwrap_or(i32::MAX);
                self.remove_instruction(pos, body.as_deref_mut());
            } else {
                i += 1;
            }
        }
    }

    /// Java `removeInstructionsInBatch`. Returns
    /// false without changing the code when the
    /// addresses require the individual path.
    fn remove_instructions_in_batch<F>(&mut self, remove: &F, body: Option<&mut MethodBody>) -> bool
    where
        F: Fn(&Avm2Instruction) -> bool,
    {
        let mut found = false;
        for ins in &self.code {
            if remove(ins) {
                found = true;
                break;
            }
        }
        if !found {
            return true;
        }
        let size = self.code.len();
        let mut addresses: Vec<i64> = vec![0; size + 1];
        let mut removed_before: Vec<i32> = vec![0; size + 1];
        let mut removed_flags: Vec<bool> = vec![false; size];
        let mut address = self.code[0].get_address();
        if address < 0 {
            return false;
        }
        let mut removed: i32 = 0;
        for i in 0..size {
            let ins = &self.code[i];
            let length = ins.get_bytes_length();
            if ins.get_address() != address || length <= 0 {
                return false;
            }
            addresses[i] = address;
            removed_before[i] = removed;
            address += i64::from(length);
            if remove(ins) {
                removed += length;
                removed_flags[i] = true;
            }
        }
        addresses[size] = address;
        removed_before[size] = removed;

        // Targets at a removed instruction map to
        // the next surviving instruction; include the
        // end of the code for trailing removals.
        for ins in &self.code {
            if remove(ins) {
                continue;
            }
            if ins.definition.if_type || ins.definition.code == avm2_instructions::LookupSwitch {
                for target in ins.get_offsets() {
                    if addresses.binary_search(&target).is_err() {
                        return false;
                    }
                }
            }
        }
        if let Some(body_ref) = &body {
            for exception in &body_ref.exceptions {
                if addresses
                    .binary_search(&i64::from(exception.from_offset))
                    .is_err()
                    || addresses
                        .binary_search(&i64::from(exception.to_offset))
                        .is_err()
                    || addresses
                        .binary_search(&i64::from(exception.target_offset))
                        .is_err()
                {
                    return false;
                }
            }
        }

        let updater = BatchUpdater {
            addresses,
            removed_before,
            removed_flags,
        };
        self.update_offsets(&updater, body);
        // Retain by the precomputed flags: the
        // predicate must not be re-evaluated
        // after `update_offsets` renumbered
        // addresses (structural matches would
        // miss shifted instructions; Java
        // removes by identity set).
        let flags = updater.removed_flags.clone();
        let old_code = std::mem::take(&mut self.code);
        self.code = old_code
            .into_iter()
            .zip(flags)
            .filter_map(|(ins, removed)| if removed { None } else { Some(ins) })
            .collect();
        true
    }
}
