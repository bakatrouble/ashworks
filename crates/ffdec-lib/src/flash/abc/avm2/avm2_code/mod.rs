// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.AVM2Code`:
//! instruction list, address bookkeeping, debug
//! file/line calculation, offset utilities, the
//! `execute` loop (`execute` submodule) and the
//! `toSourceOutput` translation loop
//! (`to_source_output` submodule), declarations
//! injection, the decode constructor, ASM export,
//! and the offset-editing family (`offset_updater` /
//! `offset_edit` / `remove_instructions` /
//! `visit_code` / `reachable_ips` submodules).
//! `removeWrongIndices` is a no-op: its Java
//! body is commented out upstream. `compact` is a
//! no-op: Java `trimToSize` is unobservable. The
//! `registerNameFormat` configuration is assumed at
//! its shipped default `"_loc%d_"`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub mod asm_source;
pub mod debug_file_line;
pub mod decode;
pub mod dup;
pub mod execute;
pub mod inject_declare_ir;
pub mod inject_handlers_ir;
pub mod inject_ir;
pub mod inject_ir_begin;
pub mod inject_ir_decl;
pub mod inject_ir_snap;
pub mod kill_segment;
pub mod method_asm;
pub mod new_function_name;
pub mod offset_edit;
pub mod offset_updater;
pub mod reachable_ips;
pub mod remove_instructions;
pub mod remove_traps;
pub mod stats;
pub mod to_graph_ir_finish;
pub mod to_graph_ir_promote;
pub mod to_graph_ir_promote_loop;
pub mod to_graph_ir_promote_scan;
pub mod to_graph_ir_tail;
pub mod to_graph_target_items;
pub mod to_source_output;
pub mod trait_asm;
pub mod visit_code;

/// Java `AVM2Code.toSourceLimit` (static; -1 = no
/// limit, the upstream default).
pub static TO_SOURCE_LIMIT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

use ash_abc_core::structured::Abc;

use crate::graph::graph::print_state::format_address;
use crate::graph::graph_source_item::GraphSourceItem;

use super::avm2_constant_pool::Avm2ConstantPool;
use super::convert_exception::ConvertException;
use super::instructions::avm2_instruction::Avm2Instruction;
use super::instructions::avm2_instructions;

/// Reserved register-name check (Java
/// `getLocalRegNamesFromDebug` reserved set,
/// `AVM2Code.java:1796-1799`, at the shipped-default
/// `registerNameFormat` `"_loc%d_"`): true iff `name` is
/// the canonical `_loc<N>_` spelling with `0 <= N <
/// max_regs`. Suffix-parse instead of materializing the
/// set: `max_regs` is the raw body header
/// `max_locals`, so a garbage body otherwise forced one
/// `HashSet` entry per claimed local (~1e9 attempts).
/// Canonical-form comparison preserves the set semantics
/// exactly (`_loc007_` was never in the Java set).
fn is_reserved_loc_name(name: &str, max_regs: i32) -> bool {
    let Some(digits) = name
        .strip_prefix("_loc")
        .and_then(|rest| rest.strip_suffix('_'))
    else {
        return false;
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(n) = digits.parse::<i64>() else {
        return false;
    };
    n >= 0 && n < i64::from(max_regs) && digits == n.to_string()
}

/// Instruction list with address bookkeeping (Java
/// `AVM2Code` core).
#[derive(Debug, Default)]
pub struct Avm2Code {
    /// Instructions (Java `code`).
    pub code: Vec<Avm2Instruction>,
    /// `toSourceOutput` call counter (Java
    /// `toSourceCount`; reset by `init_to_source`).
    pub to_source_count: i32,
}

/// End offset of an instruction slice (Java
/// `getEndOffset` core).
pub(crate) fn end_offset_of(code: &[Avm2Instruction]) -> i64 {
    match code.last() {
        None => 0,
        Some(ins) => ins.get_address() + i64::from(ins.get_bytes_length()),
    }
}

/// Address-to-position search on a slice (Java
/// `adr2posNoEx` core).
pub(crate) fn adr2pos_no_ex_of(code: &[Avm2Instruction], address: i64) -> i32 {
    let mut min: i32 = 0;
    let mut max: i32 = i32::try_from(code.len()).unwrap_or(i32::MAX) - 1;
    while max >= min {
        let mid = i32::midpoint(min, max);
        let mid_value = code[usize::try_from(mid).unwrap_or(0)].get_address();
        if mid_value == address {
            return mid;
        }
        if mid_value < address {
            min = mid + 1;
        } else {
            max = mid - 1;
        }
    }
    if address == end_offset_of(code) {
        return i32::try_from(code.len()).unwrap_or(i32::MAX);
    }
    -min - 1
}

/// Position-to-address on a slice (Java `pos2adr` core).
pub(crate) fn pos2adr_of(code: &[Avm2Instruction], pos: i32) -> i64 {
    let size = i32::try_from(code.len()).unwrap_or(i32::MAX);
    if pos == size {
        return end_offset_of(code);
    }
    code[usize::try_from(pos).unwrap_or(0)].get_address()
}

/// Address-to-position on a slice (Java `adr2pos` core).
pub(crate) fn adr2pos_of(code: &[Avm2Instruction], address: i64) -> Result<i32, ConvertException> {
    let ret = adr2pos_no_ex_of(code, address);
    if ret < 0 {
        return Err(ConvertException::new(
            &format!("Invalid jump to ofs{}", format_address(address)),
            -1,
        ));
    }
    Ok(ret)
}

impl Avm2Code {
    /// Constructs empty code (Java default constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            code: Vec::new(),
            to_source_count: 0,
        }
    }

    /// Constructs code with capacity (Java capacity
    /// constructor).
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            code: Vec::with_capacity(capacity),
            to_source_count: 0,
        }
    }

    /// Constructs from instructions (Java list
    /// constructor).
    #[must_use]
    pub fn from_instructions(code: Vec<Avm2Instruction>) -> Self {
        Self {
            code,
            to_source_count: 0,
        }
    }

    /// Number of instructions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.code.len()
    }

    /// Whether the instruction list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }

    /// Sets instruction addresses by position (Java
    /// `markOffsets`).
    pub fn mark_offsets(&mut self) {
        let mut address: i64 = 0;
        for ins in &mut self.code {
            ins.set_address(address);
            address += i64::from(ins.get_bytes_length());
        }
    }

    /// Trims capacity (Java `compact`; unobservable
    /// no-op in the port).
    pub fn compact(&mut self) {}

    /// Sets instruction operand (Java
    /// `setInstructionOperand`; upstream indexes
    /// `operands[ip]` rather than `operands[operandIndex]`
    /// — preserved as written).
    pub fn set_instruction_operand(&mut self, ip: usize, _operand_index: usize, value: i32) {
        if let Some(ins) = self.code.get_mut(ip)
            && let Some(slot) = ins.operands.get_mut(ip)
        {
            *slot = value;
        }
    }

    /// Encoded bytes of all instructions (Java
    /// `getBytes()`; the original-bytes copy stream of
    /// the two-argument overload is not ported).
    #[must_use]
    pub fn get_bytes(&self) -> Vec<u8> {
        let mut ret = Vec::new();
        for ins in &self.code {
            ret.extend_from_slice(&ins.get_bytes());
        }
        ret
    }

    /// Removes wrong constant indices (Java
    /// `removeWrongIndices` — body commented out
    /// upstream, so this is a no-op).
    pub fn remove_wrong_indices(&self, _constants: &Avm2ConstantPool) {}

    /// End address after the last instruction (Java
    /// `getEndOffset`).
    #[must_use]
    pub fn get_end_offset(&self) -> i64 {
        end_offset_of(&self.code)
    }

    /// Position of an address without throwing (Java
    /// `adr2posNoEx`): negative insertion encoding
    /// `-pos - 1` when absent.
    #[must_use]
    pub fn adr2pos_no_ex(&self, address: i64) -> i32 {
        adr2pos_no_ex_of(&self.code, address)
    }

    /// Converts address to position (Java `adr2pos`).
    pub fn adr2pos(&self, address: i64) -> Result<i32, ConvertException> {
        self.adr2pos_nearest(address, false)
    }

    /// Converts address to position, optionally nearest
    /// (Java `adr2pos(long, boolean)`).
    pub fn adr2pos_nearest(&self, address: i64, nearest: bool) -> Result<i32, ConvertException> {
        let ret = self.adr2pos_no_ex(address);
        if ret < 0 {
            if nearest && address < self.get_end_offset() {
                return Ok(-ret - 1);
            }
            return Err(ConvertException::new(
                &format!("Invalid jump to ofs{}", format_address(address)),
                -1,
            ));
        }
        Ok(ret)
    }

    /// Converts position to address (Java `pos2adr`).
    #[must_use]
    pub fn pos2adr(&self, pos: i32) -> i64 {
        pos2adr_of(&self.code, pos)
    }

    /// Instruction at an address, `None` at the end
    /// position (Java `adr2ins`).
    pub fn adr2ins(&self, address: i64) -> Result<Option<&Avm2Instruction>, ConvertException> {
        let pos = self.adr2pos_nearest(address, false)?;
        if pos == i32::try_from(self.code.len()).unwrap_or(i32::MAX) {
            return Ok(None);
        }
        Ok(self.code.get(usize::try_from(pos).unwrap_or(0)))
    }

    /// Important offsets: exception boundaries and every
    /// instruction offset (Java `getImportantOffsets`).
    #[must_use]
    pub fn get_important_offsets(
        &self,
        body: Option<&ash_abc_core::structured::MethodBody>,
        try_ends: bool,
    ) -> HashSet<i64> {
        let mut ret: HashSet<i64> = HashSet::new();
        if let Some(body) = body {
            for exception in &body.exceptions {
                if let Ok(pos) = self.adr2pos_nearest(i64::from(exception.from_offset), true) {
                    ret.insert(self.pos2adr(pos));
                }
                if try_ends
                    && let Ok(pos) = self.adr2pos_nearest(i64::from(exception.to_offset), true)
                {
                    ret.insert(self.pos2adr(pos));
                }
                ret.insert(i64::from(exception.target_offset));
            }
        }
        for ins in &self.code {
            ret.extend(ins.get_offsets());
        }
        ret
    }

    /// Local register names from debug info (Java
    /// `getLocalRegNamesFromDebug`).
    #[must_use]
    pub fn get_local_reg_names_from_debug(
        &self,
        abc: &Rc<Abc>,
        max_regs: i32,
    ) -> HashMap<i32, String> {
        let constants = Avm2ConstantPool::new(abc.clone());
        let mut reg_index_to_name: HashMap<i32, String> = HashMap::new();
        let mut reg_name_to_index: HashMap<String, i32> = HashMap::new();
        for ins in &self.code {
            if ins.definition.code == avm2_instructions::Debug && ins.operands.first() == Some(&1) {
                let Some(name_index) = ins.operands.get(1) else {
                    continue;
                };
                let name = constants.get_string(*name_index);
                if is_reserved_loc_name(&name, max_regs) {
                    continue;
                }
                let Some(reg_slot) = ins.operands.get(2) else {
                    continue;
                };
                let reg_index = reg_slot + 1;
                if let Some(existing_index) = reg_name_to_index.get(&name)
                    && *existing_index != reg_index
                {
                    return HashMap::new();
                }
                reg_name_to_index.insert(name.clone(), reg_index);
                reg_index_to_name.insert(reg_index, name);
            }
        }
        reg_index_to_name
    }

    /// Position after debugline/jump instructions (Java
    /// `getIpThroughJumpAndDebugLine`).
    pub fn get_ip_through_jump_and_debug_line(&self, ip: i32) -> Result<i32, ConvertException> {
        let size = i32::try_from(self.code.len()).unwrap_or(i32::MAX);
        if self.code.is_empty() {
            return Ok(ip);
        }
        if ip >= size {
            return Ok(size - 1);
        }
        let mut ip = ip;
        while ip < size {
            let ins = &self.code[usize::try_from(ip).unwrap_or(0)];
            if ins.definition.code == avm2_instructions::DebugLine {
                ip += 1;
            } else if ins.definition.code == avm2_instructions::Jump {
                let next_addr =
                    self.pos2adr(ip + 1) + i64::from(ins.operands.first().copied().unwrap_or(0));
                ip = self.adr2pos(next_addr)?;
            } else {
                break;
            }
        }
        if ip >= size {
            return Ok(size - 1);
        }
        Ok(ip)
    }

    /// Address after debugline/jump instructions (Java
    /// `getAddrThroughJumpAndDebugLine`).
    pub fn get_addr_through_jump_and_debug_line(&self, addr: i64) -> Result<i64, ConvertException> {
        let ip = self.adr2pos_nearest(addr, true)?;
        Ok(self.pos2adr(self.get_ip_through_jump_and_debug_line(ip)?))
    }

    /// Calculates debug file/line info on instructions
    /// (Java `calculateDebugFileLine`); see
    /// `debug_file_line` submodule.
    pub fn calculate_debug_file_line(&mut self, abc: &Rc<Abc>) {
        debug_file_line::calculate_debug_file_line(&mut self.code, abc);
    }
}
