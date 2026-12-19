// SPDX-License-Identifier: LGPL-3.0-or-later
//! ASM rendering of `AVM2Instruction`
//! (`getParams` / `getComment` / `toStringNoAddress`)
//! plus the `Multiname.toString` /
//! `namespaceToString` helpers they use. The
//! Configuration booleans read shipped defaults
//! (old-style names off, name padding off —
//! documented stand-ins until the Configuration
//! port lands). Pool getters that return defaults
//! instead of throwing render empty/zero where
//! Java would print `Unknown(i)` (documented).

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::number_context::NumberContext;
use crate::flash::ecma::number_to_string;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_source_item::GraphSourceItem;

use super::avm2_instruction::Avm2Instruction;
use super::generated::definition_table::{
    DAT_CASE_BASEOFFSET, DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_FLOAT4_INDEX,
    DAT_INT_INDEX, DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_NUMBER_CONTEXT, DAT_OFFSET,
    DAT_STRING_INDEX, DAT_UINT_INDEX, OPT_CASE_OFFSETS,
};
use super::multiname_render::{multiname_to_string, namespace_to_string};

/// Escapes a string for PCode output (Java
/// `Helper.escapePCodeString`).
#[must_use]
pub fn escape_pcode_string(value: &str) -> String {
    let mut ret = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => ret.push_str("\\n"),
            '\r' => ret.push_str("\\r"),
            '\t' => ret.push_str("\\t"),
            '\u{8}' => ret.push_str("\\b"),
            '\u{c}' => ret.push_str("\\f"),
            '\\' => ret.push_str("\\\\"),
            '"' => ret.push_str("\\\""),
            '\'' => ret.push_str("\\'"),
            c if (c as u32) < 32 => {
                let _ = core::fmt::Write::write_fmt(&mut ret, format_args!("\\x{:02x}", c as u32));
            }
            c => ret.push(c),
        }
    }
    ret
}

impl Avm2Instruction {
    /// Java `getParams`.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java operand-kind switch"
    )]
    pub fn get_params(
        &self,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) -> String {
        let mut s = String::new();
        for (i, operand_kind) in self.definition.operands.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let operand = self.operands.get(i).copied().unwrap_or(0);
            match *operand_kind {
                DAT_NAMESPACE_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&namespace_to_string(constants, operand));
                    }
                }
                DAT_MULTINAME_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else if constants.get_multiname(operand).is_some() {
                        s.push(' ');
                        s.push_str(&multiname_to_string(
                            constants,
                            operand,
                            fully_qualified_names,
                        ));
                    }
                }
                DAT_STRING_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push_str(" \"");
                        s.push_str(&escape_pcode_string(&constants.get_string(operand)));
                        s.push('"');
                    }
                }
                DAT_INT_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&constants.get_int(operand).to_string());
                    }
                }
                DAT_UINT_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&constants.get_uint(operand).to_string());
                    }
                }
                DAT_DOUBLE_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&number_to_string(constants.get_double(operand)));
                    }
                }
                DAT_FLOAT_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&number_to_string(f64::from(constants.get_float(operand))));
                    }
                }
                DAT_FLOAT4_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        for value in constants.get_float4(operand) {
                            s.push(' ');
                            s.push_str(&number_to_string(f64::from(value)));
                        }
                    }
                }
                DAT_DECIMAL_INDEX => {
                    if operand == 0 {
                        s.push_str(" null");
                    } else {
                        s.push(' ');
                        s.push_str(&constants.get_decimal(operand));
                    }
                }
                DAT_NUMBER_CONTEXT => {
                    s.push(' ');
                    s.push_str(&NumberContext::from_param(operand).to_string());
                }
                DAT_OFFSET => {
                    s.push(' ');
                    s.push_str("ofs");
                    s.push_str(&format_address(
                        self.get_address()
                            + i64::from(operand)
                            + i64::from(self.get_bytes_length()),
                    ));
                }
                DAT_CASE_BASEOFFSET => {
                    s.push(' ');
                    s.push_str("ofs");
                    s.push_str(&format_address(self.get_address() + i64::from(operand)));
                }
                OPT_CASE_OFFSETS => {
                    s.push_str(" [");
                    let mut first = true;
                    for case_operand in self.operands.iter().skip(i + 1) {
                        if !first {
                            s.push_str(", ");
                        }
                        first = false;
                        s.push_str("ofs");
                        s.push_str(&format_address(
                            self.get_address() + i64::from(*case_operand),
                        ));
                    }
                    s.push(']');
                }
                _ => {
                    s.push(' ');
                    s.push_str(&operand.to_string());
                }
            }
        }
        s
    }

    /// Java `getComment` rendering (the raw comment
    /// field getter is `get_comment` on the core type).
    #[must_use]
    pub fn get_asm_comment(&self) -> String {
        if self.is_ignored() {
            return " ;ignored".to_string();
        }
        match &self.comment {
            None => String::new(),
            Some(comment) if comment.is_empty() => String::new(),
            Some(comment) => format!(" ;{comment}"),
        }
    }

    /// Java `toStringNoAddress` (old-style names and
    /// name padding are off at shipped defaults;
    /// see module doc).
    #[must_use]
    pub fn to_string_no_address(
        &self,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) -> String {
        let mut s = self.definition.name.to_string();
        s.push_str(&self.get_params(constants, fully_qualified_names));
        s.push_str(&self.get_asm_comment());
        s.trim().to_string()
    }
    /// Java `toString()` (name plus raw operands).
    #[must_use]
    pub fn to_plain_string(&self) -> String {
        let mut s = self.definition.name.to_string();
        for operand in &self.operands {
            s.push(' ');
            s.push_str(&operand.to_string());
        }
        s
    }

    /// Java `toString(GraphTextWriter, LocalData)`
    /// (constants passed directly — documented
    /// adaptation; Java reads them from localData).
    pub fn to_string_into(
        &self,
        writer: &mut GraphTextWriter,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) {
        writer.append(&format!(
            "{} {:<30}{}",
            format_address(self.get_address()),
            byte_arr_to_string(&self.get_bytes()),
            self.definition.name
        ));
        writer.append(&self.get_params(constants, fully_qualified_names));
        writer.append(&self.get_asm_comment());
    }
}

/// Java `Helper.byteArrToString`.
#[must_use]
pub fn byte_arr_to_string(bytes: &[u8]) -> String {
    let mut ret = String::from("[");
    for (i, byte) in bytes.iter().enumerate() {
        if i > 0 {
            ret.push(' ');
        }
        let _ = core::fmt::Write::write_fmt(&mut ret, format_args!("{byte:02x}"));
    }
    ret.push(']');
    ret
}
