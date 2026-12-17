// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.toASMSource` (ASM/PCode export).
//! Configuration booleans read shipped defaults
//! (indent/label-on-separate-line true, show-all-
//! addresses false, offset-matching limit 20000 —
//! documented stand-ins pending the Configuration
//! port). Method-body trait headers render via
//! `trait_asm` (6e-8).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Method, MethodBody};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::multiname_render::multiname_to_string;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_source_item::GraphSourceItem;

use super::Avm2Code;

/// Script export mode (Java `ScriptExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptExportMode {
    /// Hex dump of the code bytes.
    Hex,
    /// PCode listing.
    Pcode,
    /// PCode with per-instruction hex comments.
    PcodeHex,
    /// Constants mode (unsupported upstream).
    Constants,
}

/// Shipped `Configuration.indentAs3PCode` default.
const INDENT_AS3_PCODE: bool = true;
/// Shipped `Configuration.labelOnSeparateLineAs3PCode` default.
const LABEL_ON_SEPARATE_LINE: bool = true;
/// Shipped `Configuration.showAllAddresses` default.
const SHOW_ALL_ADDRESSES: bool = false;
/// Shipped `Configuration.limitAs3PCodeOffsetMatching` default.
const LIMIT_OFFSET_MATCHING: usize = 20000;

/// Java `Helper.bytesToHexString`.
fn bytes_to_hex_string(bytes: &[u8]) -> String {
    let mut ret = String::new();
    for (i, byte) in bytes.iter().enumerate() {
        if i > 0 {
            ret.push(' ');
        }
        let _ = core::fmt::Write::write_fmt(&mut ret, format_args!("{byte:02x}"));
    }
    ret
}

/// Java `Helper.byteArrayToHex(writer, data, 8, 8,
/// false, false)` (no address prefix, no char column).
fn byte_array_to_hex(writer: &mut GraphTextWriter, data: &[u8]) {
    let bytes_per_row = 8usize;
    let row_count = data.len().div_ceil(bytes_per_row);
    for row in 0..row_count {
        if row > 0 {
            writer.new_line();
        }
        for i in 0..bytes_per_row {
            let idx = row * bytes_per_row + i;
            if idx < data.len() {
                writer.append(&format!("{:02x} ", data[idx]));
            }
        }
    }
    writer.new_line();
}

impl Avm2Code {
    /// Java `toASMSource(abc, constants)` convenience
    /// (PCode into a fresh writer).
    #[must_use]
    pub fn to_asm_source(&self, abc: &Rc<Abc>) -> String {
        let constants = Avm2ConstantPool::new(abc.clone());
        let mut writer = GraphTextWriter::new();
        self.to_asm_source_into(
            abc,
            &constants,
            None,
            None,
            &mut Vec::new(),
            ScriptExportMode::Pcode,
            &mut writer,
        );
        writer.as_str().to_string()
    }

    /// Java `toASMSource` writer form.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "Java signature arity forwarded; export phases kept sequential like upstream"
    )]
    pub fn to_asm_source_into(
        &self,
        abc: &Rc<Abc>,
        constants: &Avm2ConstantPool,
        info: Option<&Method>,
        body: Option<&MethodBody>,
        output_map: &mut Vec<i32>,
        export_mode: ScriptExportMode,
        writer: &mut GraphTextWriter,
    ) {
        if let Some(method) = info {
            writer.append("method");
            if INDENT_AS3_PCODE {
                writer.indent();
            }
            writer.new_line();
            super::method_asm::method_to_asm_source(method, abc, constants, writer);
        }
        writer.new_line();

        let important_offsets: HashSet<i64> = self.get_important_offsets(body, true);
        if let Some(body) = body {
            writer.append("body");
            if INDENT_AS3_PCODE {
                writer.indent();
            }
            writer.new_line();
            writer.append("maxstack ");
            writer.append_int(i32::try_from(body.max_stack).unwrap_or(i32::MAX));
            writer.new_line();
            writer.append("localcount ");
            writer.append_int(i32::try_from(body.max_locals).unwrap_or(i32::MAX));
            writer.new_line();
            writer.append("initscopedepth ");
            writer.append_int(i32::try_from(body.init_scope_depth).unwrap_or(i32::MAX));
            writer.new_line();
            writer.append("maxscopedepth ");
            writer.append_int(i32::try_from(body.max_scope_depth).unwrap_or(i32::MAX));
            writer.new_line();
            for trait_ in &body.traits {
                super::trait_asm::convert_trait_header(trait_, abc, constants, writer);
                if INDENT_AS3_PCODE {
                    writer.unindent();
                }
                writer.append("end ; trait");
                writer.new_line();
            }
        }

        writer.new_line();
        writer.append("code");
        if INDENT_AS3_PCODE {
            writer.indent();
        }
        writer.new_line();
        let mut ip: i32 = 0;
        let mark_offsets = self.code.len() <= LIMIT_OFFSET_MATCHING;

        match export_mode {
            ScriptExportMode::Hex => {
                writer.append("#hexdata");
                writer.new_line();
                writer.new_line();
                byte_array_to_hex(writer, &self.get_bytes());
            }
            ScriptExportMode::Pcode | ScriptExportMode::PcodeHex => {
                for instruction in &self.code {
                    let addr = instruction.get_address();
                    if export_mode == ScriptExportMode::PcodeHex {
                        writer.append("; ");
                        writer.append(&bytes_to_hex_string(&instruction.get_bytes()));
                        writer.new_line();
                    }
                    if SHOW_ALL_ADDRESSES || important_offsets.contains(&addr) {
                        let label = format!("ofs{}:", format_address(addr));
                        if LABEL_ON_SEPARATE_LINE && INDENT_AS3_PCODE {
                            writer.unindent();
                            writer.unindent();
                            writer.unindent();
                        }
                        writer.append(&label);
                        if LABEL_ON_SEPARATE_LINE {
                            writer.new_line();
                            if INDENT_AS3_PCODE {
                                writer.indent();
                                writer.indent();
                                writer.indent();
                            }
                        }
                    }
                    if !instruction.is_ignored() {
                        let _ = mark_offsets;
                        writer.append(&instruction.to_string_no_address(constants, &[]));
                        writer.new_line();
                        output_map.push(ip);
                    }
                    ip += 1;
                }
            }
            ScriptExportMode::Constants => {
                writer.append("Constant export mode is not supported.");
                writer.new_line();
            }
        }
        if INDENT_AS3_PCODE {
            writer.unindent();
        }
        writer.append("end ; code");
        writer.new_line();
        if let Some(body) = body {
            for (e, exception) in body.exceptions.iter().enumerate() {
                writer.append("try");
                writer.append(" from ");
                writer.append("ofs");
                writer.append(&format_address(
                    self.nearest_address(i64::from(exception.from_offset)),
                ));
                writer.append(" to ");
                writer.append("ofs");
                writer.append(&format_address(
                    self.nearest_address(i64::from(exception.to_offset)),
                ));
                writer.append(" target ");
                writer.append("ofs");
                writer.append(&format_address(i64::from(exception.target_offset)));
                writer.append(" type ");
                let type_text = if exception.type_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.type_name).unwrap_or(0),
                        &[],
                    )
                };
                writer.hilight_special_with_value(
                    &type_text,
                    HighlightSpecialType::TryType,
                    &e.to_string(),
                );
                writer.append(" name ");
                let name_text = if exception.variable_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.variable_name).unwrap_or(0),
                        &[],
                    )
                };
                writer.hilight_special_with_value(
                    &name_text,
                    HighlightSpecialType::TryName,
                    &e.to_string(),
                );
                writer.append(" end");
                writer.new_line();
            }
            if INDENT_AS3_PCODE {
                writer.unindent();
            }
            writer.append("end ; body");
            writer.new_line();
        }
        if info.is_some() {
            if INDENT_AS3_PCODE {
                writer.unindent();
            }
            writer.append("end ; method");
            writer.new_line();
        }
    }

    /// Nearest instruction address for an offset
    /// (Java `pos2adr(adr2pos(addr, true))`; on miss
    /// the raw offset is used — documented deviation,
    /// Java throws).
    fn nearest_address(&self, address: i64) -> i64 {
        match self.adr2pos_nearest(address, true) {
            Ok(pos) => self.pos2adr(pos),
            Err(_) => address,
        }
    }
}
