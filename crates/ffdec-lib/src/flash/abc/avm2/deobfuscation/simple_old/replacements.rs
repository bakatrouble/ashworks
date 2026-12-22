// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `InstructionReplacements` inner
//! class of `AVM2DeobfuscatorSimpleOld`
//! (pending instruction replacements +
//! batched branch folds with offset updates).

use std::collections::{BTreeMap, HashMap};

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_code::offset_updater::OffsetUpdater;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::graph::graph_source_item::GraphSourceItem;

/// Pending replacements + branch folds (Java
/// `InstructionReplacements`).
pub struct InstructionReplacements<'a> {
    code: &'a mut Avm2Code,
    pending: BTreeMap<usize, Avm2Instruction>,
    branches: BTreeMap<usize, (i32, i32)>,
    batch_branches: bool,
    predecessors: Option<HashMap<i32, Vec<i32>>>,
}

struct FlushUpdater {
    addresses: Vec<i64>,
    deltas: Vec<i64>,
}

impl FlushUpdater {
    fn delta(&self, address: i64) -> i64 {
        let low = self
            .addresses
            .partition_point(|candidate| *candidate < address);
        self.deltas[low]
    }
}

impl OffsetUpdater for FlushUpdater {
    fn update_instruction_offset(&self, address: i64) -> i64 {
        address + self.delta(address)
    }

    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32 {
        i32::try_from(i64::from(offset) + self.delta(target_address) - self.delta(ins_addr))
            .unwrap_or(i32::MAX)
    }
}

struct FlushBranchesUpdater {
    addresses: Vec<i64>,
    deltas: Vec<i64>,
    anchors: Vec<i64>,
}

impl FlushBranchesUpdater {
    fn shift(&self, address: i64) -> i64 {
        match self.addresses.binary_search(&address) {
            Ok(index) => self.deltas[index] + self.anchors[index],
            Err(insertion) => self.deltas[insertion],
        }
    }
}

impl OffsetUpdater for FlushBranchesUpdater {
    fn update_instruction_offset(&self, address: i64) -> i64 {
        address + self.shift(address)
    }

    fn update_operand_offset(&self, ins_addr: i64, target_address: i64, offset: i32) -> i32 {
        let mut target_shift = self.shift(target_address);
        if ins_addr > target_address
            && let Ok(target_index) = self.addresses.binary_search(&target_address)
        {
            // Match insertInstruction(..., true):
            // a backward jump to the insertion
            // point still enters before its pops.
            target_shift -= self.anchors[target_index];
        }
        i32::try_from(i64::from(offset) + target_shift - self.shift(ins_addr)).unwrap_or(i32::MAX)
    }
}

impl<'a> InstructionReplacements<'a> {
    /// Constructs replacements (Java ctor;
    /// batch mode unless a newfunction exists).
    pub fn new(code: &'a mut Avm2Code) -> Self {
        let batch_branches = !code
            .code
            .iter()
            .any(|ins| ins.definition.code == op::NewFunction);
        Self {
            code,
            pending: BTreeMap::new(),
            branches: BTreeMap::new(),
            batch_branches,
            predecessors: None,
        }
    }

    /// Borrowed code (Java `code` field view).
    #[must_use]
    pub fn code_ref(&self) -> &Avm2Code {
        self.code
    }

    /// Mutable code (Java `code` field view).
    pub fn code_ref_mut(&mut self) -> &mut Avm2Code {
        self.code
    }

    /// Whether branch folds batch (Java
    /// `batchBranches`).
    #[must_use]
    pub const fn batch_branches(&self) -> bool {
        self.batch_branches
    }

    /// Whether a branch fold is pending at an
    /// index (Java `branches.containsKey`).
    #[must_use]
    pub fn has_branch(&self, index: usize) -> bool {
        self.branches.contains_key(&index)
    }

    /// Records a branch fold (Java
    /// `foldBranch`): target index (`-1` = not
    /// taken) + pop count.
    pub fn fold_branch(&mut self, index: usize, target: i32, pop_count: i32) {
        self.branches.insert(index, (target, pop_count));
    }

    /// Instruction at an index or its pending
    /// replacement (Java `get`).
    #[must_use]
    pub fn get(&self, index: usize) -> Avm2Instruction {
        self.pending.get(&index).map_or_else(
            || self.code.code[index].dup(),
            crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction::dup,
        )
    }

    /// Queues a replacement (Java `put`).
    pub fn put(&mut self, index: usize, instruction: Avm2Instruction) {
        let mut instruction = instruction;
        instruction.set_address(self.code.code[index].get_address());
        self.pending.insert(index, instruction);
    }

    /// Predecessor lists (Java
    /// `getPredecessors`, cached `visitCode`).
    pub fn get_predecessors(&mut self, body: &MethodBody) -> HashMap<i32, Vec<i32>> {
        if self.predecessors.is_none() {
            self.predecessors = Some(self.code.visit_code_body(body));
        }
        self.predecessors.clone().unwrap_or_default()
    }

    /// Drops cached predecessors (Java
    /// `invalidateControlFlow`).
    pub fn invalidate_control_flow(&mut self) {
        self.predecessors = None;
    }

    /// Applies pending replacements (Java
    /// `flush`).
    pub fn flush(&mut self, body: &mut MethodBody) {
        if self.pending.is_empty() {
            return;
        }
        let mut addresses: Vec<i64> = Vec::with_capacity(self.pending.len());
        let mut deltas: Vec<i64> = vec![0; self.pending.len() + 1];
        for (index, (key, replacement)) in self.pending.iter().enumerate() {
            let original = &self.code.code[*key];
            addresses.push(original.get_address());
            deltas[index + 1] = deltas[index]
                + i64::from(replacement.get_bytes_length() - original.get_bytes_length());
        }
        let updater = FlushUpdater { addresses, deltas };
        self.code.update_offsets(&updater, Some(body));
        let pending = std::mem::take(&mut self.pending);
        for (key, replacement) in pending {
            let address = self.code.code[key].get_address();
            let mut replacement = replacement;
            replacement.set_address(address);
            self.code.code[key] = replacement;
        }
    }

    /// Applies branch folds (Java
    /// `flushBranches`); returns whether any
    /// branch was folded.
    pub fn flush_branches(&mut self, body: &mut MethodBody) -> bool {
        if self.branches.is_empty() {
            return false;
        }
        let count = self.branches.len();
        let mut addresses: Vec<i64> = Vec::with_capacity(count);
        let mut deltas: Vec<i64> = vec![0; count + 1];
        let mut anchors: Vec<i64> = Vec::with_capacity(count);
        for (slot, (key, (target, pop_count))) in self.branches.iter().enumerate() {
            let original = &self.code.code[*key];
            let taken = *target >= 0;
            addresses.push(original.get_address());
            anchors.push(i64::from(if taken { *pop_count } else { pop_count - 1 }));
            deltas[slot + 1] = deltas[slot] + i64::from(*pop_count) + if taken { 4 } else { 0 }
                - i64::from(original.get_bytes_length());
        }
        let updater = FlushBranchesUpdater {
            addresses,
            deltas,
            anchors,
        };
        self.code.update_offsets(&updater, Some(body));

        let branches = std::mem::take(&mut self.branches);
        let mut result: Vec<Avm2Instruction> = Vec::with_capacity(self.code.code.len() + count);
        let old_code_len = self.code.code.len();
        for index in 0..old_code_len {
            let original = &self.code.code[index];
            let Some((target, pop_count)) = branches.get(&index).copied() else {
                result.push(original.dup());
                continue;
            };
            let taken = target >= 0;
            let mut address =
                original.get_address() - i64::from(if taken { pop_count } else { pop_count - 1 });
            for _ in 0..pop_count {
                result.push(Avm2Instruction::new_with_code(address, op::Pop, Vec::new()));
                address += 1;
            }
            if taken {
                let target_usize = usize::try_from(target).unwrap_or(usize::MAX);
                let mut target_address = self.code.code[target_usize].get_address();
                if target_usize < index
                    && let Some((target_branch_target, target_pop_count)) =
                        branches.get(&target_usize).copied()
                {
                    target_address -= i64::from(if target_branch_target >= 0 {
                        target_pop_count
                    } else {
                        target_pop_count - 1
                    });
                }
                let operand = i32::try_from(target_address - address - 4).unwrap_or(i32::MAX);
                result.push(Avm2Instruction::new_with_code(
                    address,
                    op::Jump,
                    vec![operand],
                ));
            }
        }
        self.code.code = result;
        self.invalidate_control_flow();
        true
    }
}
