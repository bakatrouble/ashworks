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
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_source_item::GraphSourceItem;

use super::avm2_instruction::Avm2Instruction;
use super::generated::definition_table::{
    DAT_CASE_BASEOFFSET, DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_FLOAT4_INDEX,
    DAT_INT_INDEX, DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_NUMBER_CONTEXT, DAT_OFFSET,
    DAT_STRING_INDEX, DAT_UINT_INDEX, OPT_CASE_OFFSETS,
};
use genco_lang_avmasm::{InstructionItem, Operand};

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
    /// Java `getParams`, as structured operands
    /// (pool resolution stays here; rendering is
    /// `genco_lang_avmasm::Operand`).
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "flat dispatch kept together so every case is auditable in one place"
    )]
    pub fn get_operands(
        &self,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) -> Vec<Operand> {
        let mut operands = Vec::new();
        for (index, operand_kind) in self.definition.operands.iter().enumerate() {
            let operand = self.operands.get(index).copied().unwrap_or(0);
            match *operand_kind {
                DAT_NAMESPACE_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(namespace_to_string(constants, operand))
                    });
                }
                DAT_MULTINAME_INDEX => {
                    if operand == 0 {
                        operands.push(Operand::Null);
                    } else if constants.get_multiname(operand).is_some() {
                        operands.push(Operand::Raw(multiname_to_string(
                            constants,
                            operand,
                            fully_qualified_names,
                        )));
                    }
                }
                DAT_STRING_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Str(constants.get_string(operand))
                    });
                }
                DAT_INT_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(constants.get_int(operand).to_string())
                    });
                }
                DAT_UINT_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(constants.get_uint(operand).to_string())
                    });
                }
                DAT_DOUBLE_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(number_to_string(constants.get_double(operand)))
                    });
                }
                DAT_FLOAT_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(number_to_string(f64::from(constants.get_float(operand))))
                    });
                }
                DAT_FLOAT4_INDEX => {
                    if operand == 0 {
                        operands.push(Operand::Null);
                    } else {
                        let values = constants.get_float4(operand);
                        operands.push(Operand::Float4([
                            number_to_string(f64::from(values[0])),
                            number_to_string(f64::from(values[1])),
                            number_to_string(f64::from(values[2])),
                            number_to_string(f64::from(values[3])),
                        ]));
                    }
                }
                DAT_DECIMAL_INDEX => {
                    operands.push(if operand == 0 {
                        Operand::Null
                    } else {
                        Operand::Raw(constants.get_decimal(operand))
                    });
                }
                DAT_NUMBER_CONTEXT => {
                    operands.push(Operand::Raw(NumberContext::from_param(operand).to_string()));
                }
                DAT_OFFSET => {
                    operands.push(Operand::Label(format!(
                        "ofs{}",
                        format_address(
                            self.get_address()
                                + i64::from(operand)
                                + i64::from(self.get_bytes_length()),
                        )
                    )));
                }
                DAT_CASE_BASEOFFSET => {
                    operands.push(Operand::Label(format!(
                        "ofs{}",
                        format_address(self.get_address() + i64::from(operand))
                    )));
                }
                OPT_CASE_OFFSETS => {
                    operands.push(Operand::CaseLabels(
                        self.operands[index + 1..]
                            .iter()
                            .map(|case_operand| {
                                format!(
                                    "ofs{}",
                                    format_address(self.get_address() + i64::from(*case_operand))
                                )
                            })
                            .collect(),
                    ));
                }
                _ => {
                    operands.push(Operand::Raw(operand.to_string()));
                }
            }
        }
        operands
    }

    /// Java `getComment` rendering (the raw comment
    /// field getter is `get_comment` on the core type).
    #[must_use]
    pub fn instruction_item(
        &self,
        constants: &Avm2ConstantPool,
        fully_qualified_names: &[DottedChain],
    ) -> InstructionItem {
        let item = InstructionItem::new(
            self.definition.name,
            self.get_operands(constants, fully_qualified_names),
        );
        if self.is_ignored() {
            item.with_comment("ignored")
        } else if let Some(comment) = &self.comment
            && !comment.is_empty()
        {
            item.with_comment(comment)
        } else {
            item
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
        self.instruction_item(constants, fully_qualified_names)
            .render()
            .trim()
            .to_string()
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
}
