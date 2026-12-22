// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.instructions.AVM2Instruction`
//! (data core): definition + operands + address/line/file
//! state, byte encoding, offsets, and `GraphSourceItem`
//! delegation. `translate` is a no-op until the AVM2Code
//! slice ports per-opcode translation; `get_param` lands
//! with `AVM2ConstantPool`.

use std::cell::Cell;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

use super::generated::definition_table::{
    DAT_CASE_BASEOFFSET, DAT_OFFSET, OPT_CASE_OFFSETS, OPT_S8, OPT_S16, OPT_S24, OPT_U8, OPT_U30,
};
use super::instruction_definition::InstructionDefinition;

/// AVM2 instruction (Java `AVM2Instruction`).
#[derive(Debug)]
pub struct Avm2Instruction {
    /// Definition (Java `definition`).
    pub definition: InstructionDefinition,
    /// Operands (Java `operands`, null when empty).
    pub operands: Vec<i32>,
    address: i64,
    /// Comment (Java `comment`).
    pub comment: Option<String>,
    /// Deobfuscate-invalid marker (Java
    /// definition replaced by
    /// `DeobfuscateInvalidIns`): when set,
    /// translation yields an `InvalidAVM2Item`
    /// with this reason instead of the opcode
    /// behavior.
    pub invalid_reason: Option<String>,
    ignored: Cell<bool>,
    line: i32,
    file: Option<String>,
    virtual_address: Cell<i64>,
}

impl Avm2Instruction {
    /// Field-wise value copy (bytecode duplication;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn dup(&self) -> Self {
        Self {
            definition: self.definition.clone(),
            operands: self.operands.clone(),
            address: self.address,
            comment: self.comment.clone(),
            invalid_reason: self.invalid_reason.clone(),
            ignored: Cell::new(self.ignored.get()),
            line: self.line,
            file: self.file.clone(),
            virtual_address: Cell::new(self.virtual_address.get()),
        }
    }

    /// Constructs from code + operands (Java constructor via
    /// `AVM2Code.instructionSet[code]`).
    #[must_use]
    pub fn new_with_code(offset: i64, instruction_code: i32, operands: Vec<i32>) -> Self {
        let definition = super::instruction_set_at(instruction_code)
            .cloned()
            .unwrap_or_else(|| InstructionDefinition::unknown(instruction_code));
        Self::new(offset, definition, operands)
    }

    /// Constructs from a definition (Java constructor).
    #[must_use]
    pub fn new(address: i64, definition: InstructionDefinition, operands: Vec<i32>) -> Self {
        Self {
            definition,
            operands,
            address,
            comment: None,
            invalid_reason: None,
            ignored: Cell::new(false),
            line: 0,
            file: None,
            virtual_address: Cell::new(-1),
        }
    }

    /// Sets address (Java `setAddress`).
    pub fn set_address(&mut self, address: i64) {
        self.address = address;
    }

    /// Sets file/line (Java `setFileLine`).
    pub fn set_file_line(&mut self, file: Option<String>, line: i32) {
        self.file = file;
        self.line = line;
    }

    /// Encoded bytes (Java `getBytes`).
    #[must_use]
    pub fn get_bytes(&self) -> Vec<u8> {
        let mut ret = vec![u8::try_from(self.definition.code & 0xff).unwrap_or(0)];
        for (i, opt) in self.definition.operands.iter().enumerate() {
            let size_type = opt & 0xff00;
            let value = self.operands.get(i).copied().unwrap_or(0);
            match size_type {
                OPT_S24 => {
                    ret.extend_from_slice(&(value & 0xff_ff_ff).to_le_bytes()[..3]);
                }
                OPT_U30 | OPT_S16 => {
                    write_u30(&mut ret, value);
                }
                // Java U8 and S8 both write the low byte.
                OPT_U8 | OPT_S8 => ret.push(u8::try_from(value & 0xff).unwrap_or(0)),
                OPT_CASE_OFFSETS => {
                    write_u30(&mut ret, value);
                    for case_value in self.operands.iter().skip(i + 1) {
                        ret.extend_from_slice(&(case_value & 0xff_ff_ff).to_le_bytes()[..3]);
                    }
                }
                _ => {}
            }
        }
        ret
    }

    /// Byte-length of one U30 (Java
    /// `ABCOutputStream.getU30ByteLength`).
    #[must_use]
    pub fn u30_byte_length(value: i32) -> i32 {
        let mut v = value.cast_unsigned() & 0x7fff_ffff;
        let mut length = 1;
        while v >= 0x80 {
            v >>= 7;
            length += 1;
        }
        length
    }

    /// Absolute offsets of branch/switch targets (Java
    /// `getOffsets`).
    #[must_use]
    pub fn get_offsets(&self) -> Vec<i64> {
        let mut ret = Vec::new();
        for (i, operand_type) in self.definition.operands.iter().enumerate() {
            let value = i64::from(self.operands.get(i).copied().unwrap_or(0));
            match *operand_type {
                DAT_OFFSET => {
                    ret.push(self.address + value + i64::from(self.get_bytes_length()));
                }
                DAT_CASE_BASEOFFSET => {
                    ret.push(self.address + value);
                }
                OPT_CASE_OFFSETS => {
                    for case_value in self.operands.iter().skip(i + 1) {
                        ret.push(self.address + i64::from(*case_value));
                    }
                }
                _ => {}
            }
        }
        ret
    }

    /// Target address of a jump (Java `getTargetAddress`:
    /// address + 4 + operands[0], the 4 is hardcoded upstream).
    #[must_use]
    pub fn get_target_address(&self) -> i64 {
        self.address + 4 + i64::from(self.operands.first().copied().unwrap_or(0))
    }

    /// Sets jump target offset (Java `setTargetOffset`).
    pub fn set_target_offset(&mut self, offset: i32) {
        if let Some(first) = self.operands.first_mut() {
            *first = offset;
        }
    }

    /// Comment getter (Java `getComment`).
    #[must_use]
    pub fn get_comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Operand parameter value (Java `getParam`); pool
    /// object cases without a port `EcmaValue` variant
    /// (multiname/decimal/float/float4) yield
    /// `Undefined` until those types land.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "Java getParam returns the long offset widened to double"
    )]
    pub fn get_param(
        &self,
        constants: &crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool,
        idx: usize,
    ) -> crate::flash::EcmaValue {
        use super::generated::definition_table::{
            DAT_CASE_BASEOFFSET, DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX,
            DAT_FLOAT4_INDEX, DAT_INT_INDEX, DAT_MULTINAME_INDEX, DAT_STRING_INDEX, DAT_UINT_INDEX,
        };
        use crate::flash::EcmaValue;
        let operand = self.operands.get(idx).copied().unwrap_or(0);
        match self.definition.operands.get(idx).copied().unwrap_or(0) {
            DAT_MULTINAME_INDEX | DAT_DECIMAL_INDEX | DAT_FLOAT_INDEX | DAT_FLOAT4_INDEX => {
                EcmaValue::Undefined
            }
            DAT_STRING_INDEX => EcmaValue::Str(constants.get_string(operand)),
            DAT_INT_INDEX => EcmaValue::Number(f64::from(constants.get_int(operand))),
            DAT_UINT_INDEX => EcmaValue::Number(f64::from(constants.get_uint(operand))),
            DAT_DOUBLE_INDEX => EcmaValue::Number(constants.get_double(operand)),
            DAT_OFFSET => EcmaValue::Number(
                (self.address + i64::from(operand) + i64::from(self.get_bytes_length())) as f64,
            ),
            DAT_CASE_BASEOFFSET => EcmaValue::Number((self.address + i64::from(operand)) as f64),
            _ => EcmaValue::Number(f64::from(operand)),
        }
    }

    /// Java `getParamAsLong`: `getParam` cast to `Long`.
    /// Non-number params (Java would throw
    /// `ClassCastException`) port as 0.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (Long) cast of the double param value truncates the same way"
    )]
    pub fn get_param_as_long(
        &self,
        constants: &crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool,
        idx: usize,
    ) -> i64 {
        match self.get_param(constants, idx) {
            crate::flash::EcmaValue::Number(value) => value as i64,
            _ => 0,
        }
    }
}

fn write_u30(out: &mut Vec<u8>, value: i32) {
    let mut v = value.cast_unsigned() & 0x7fff_ffff;
    loop {
        if v < 0x80 {
            out.push(u8::try_from(v).unwrap_or(0));
            return;
        }
        out.push(u8::try_from((v & 0x7f) | 0x80).unwrap_or(0));
        v >>= 7;
    }
}

impl GraphSourceItem for Avm2Instruction {
    fn source_as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn translate(
        &self,
        _local_data: &mut dyn BaseLocalData,
        _stack: &mut TranslateStack,
        _output: &mut Vec<ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
        // Per-opcode translation lands with the AVM2Code
        // slice (Java delegates to definition.translate).
    }

    fn get_stack_pop_count(&self, _local_data: &dyn BaseLocalData, _stack: &TranslateStack) -> i32 {
        self.definition.stack_pop
    }

    fn get_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        self.definition.stack_push
    }

    fn get_file_offset(&self) -> i64 {
        -1
    }

    fn is_jump(&self) -> bool {
        self.definition.code == 0x10
    }

    fn is_branch(&self) -> bool {
        self.definition.if_type || self.definition.code == 0x1b
    }

    fn is_exit(&self) -> bool {
        matches!(self.definition.code, 0x03 | 0x47 | 0x48)
    }

    fn get_address(&self) -> i64 {
        self.address
    }

    fn get_line_offset(&self) -> i64 {
        if self.virtual_address.get() > -1 {
            self.virtual_address.get()
        } else {
            self.address
        }
    }

    fn get_branches(&self, code: &dyn GraphSource) -> Vec<i32> {
        let mut ret = Vec::new();
        if self.definition.if_type {
            ret.push(code.adr2pos(self.get_target_address()));
            if self.definition.code != 0x10 {
                ret.push(code.adr2pos(self.address + i64::from(self.get_bytes_length())));
            }
        }
        if self.definition.code == 0x1b {
            ret.push(
                code.adr2pos(self.address + i64::from(self.operands.first().copied().unwrap_or(0))),
            );
            for case_value in self.operands.iter().skip(2) {
                ret.push(code.adr2pos(self.address + i64::from(*case_value)));
            }
        }
        ret
    }

    fn is_ignored(&self) -> bool {
        self.ignored.get()
    }

    fn set_ignored(&self, ignored: bool, _pos: i32) {
        self.ignored.set(ignored);
    }

    fn is_deobfuscate_pop(&self) -> bool {
        self.definition.name == "ffdec_deobfuscatepop"
    }

    fn get_line(&self) -> i32 {
        self.line
    }

    fn get_file(&self) -> String {
        self.file.clone().unwrap_or_default()
    }

    fn get_bytes_length(&self) -> i32 {
        let mut count = 1;
        for (i, opt) in self.definition.operands.iter().enumerate() {
            let size_type = opt & 0xff00;
            let value = self.operands.get(i).copied().unwrap_or(0);
            match size_type {
                OPT_S24 => count += 3,
                OPT_U30 | OPT_S16 => count += Self::u30_byte_length(value),
                OPT_U8 | OPT_S8 => count += 1,
                OPT_CASE_OFFSETS => {
                    count += Self::u30_byte_length(value);
                    count += 3 * i32::try_from(self.operands.len().saturating_sub(i + 1))
                        .unwrap_or(i32::MAX);
                }
                _ => {}
            }
        }
        count
    }

    fn get_virtual_address(&self) -> i64 {
        self.virtual_address.get()
    }

    fn set_virtual_address(&self, virtual_address: i64) {
        self.virtual_address.set(virtual_address);
    }
}
