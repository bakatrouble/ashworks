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

use ash_abc_core::structured::{Abc, Method, MethodBody};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::multiname_render::multiname_to_string;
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
fn byte_array_to_hex(out: &mut genco_lang_as3::Tokens, data: &[u8]) {
    let bytes_per_row = 8usize;
    for (row, chunk) in data.chunks(bytes_per_row).enumerate() {
        if row > 0 {
            out.push();
        }
        for byte in chunk {
            out.append(format!("{byte:02x} "));
        }
    }
    out.push();
}

impl Avm2Code {
    /// Java `toASMSource(abc, constants)` convenience
    /// (PCode into a fresh writer).
    #[must_use]
    pub fn to_asm_source(&self, abc: &Rc<Abc>) -> String {
        let constants = Avm2ConstantPool::new(abc.clone());
        let mut out = genco_lang_as3::Tokens::new();
        self.to_asm_source_into(
            abc,
            &constants,
            None,
            None,
            &mut Vec::new(),
            ScriptExportMode::Pcode,
            &mut out,
        );
        genco_lang_as3::FormatOptions::default()
            .format(&out)
            .unwrap_or_default()
    }

    /// Java `toASMSource` writer form.
    #[expect(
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
        out: &mut genco_lang_as3::Tokens,
    ) {
        if let Some(method) = info {
            out.append("method");
            if INDENT_AS3_PCODE {
                out.indent();
            }
            out.push();
            super::method_asm::method_to_asm_source(method, abc, constants, out);
        }
        out.push();

        let important_offsets: HashSet<i64> = self.get_important_offsets(body, true);
        if let Some(body) = body {
            out.append("body");
            if INDENT_AS3_PCODE {
                out.indent();
            }
            out.push();
            out.append("maxstack ");
            out.append((i32::try_from(body.max_stack).unwrap_or(i32::MAX)).to_string());
            out.push();
            out.append("localcount ");
            out.append((i32::try_from(body.max_locals).unwrap_or(i32::MAX)).to_string());
            out.push();
            out.append("initscopedepth ");
            out.append((i32::try_from(body.init_scope_depth).unwrap_or(i32::MAX)).to_string());
            out.push();
            out.append("maxscopedepth ");
            out.append((i32::try_from(body.max_scope_depth).unwrap_or(i32::MAX)).to_string());
            out.push();
            for trait_ in &body.traits {
                super::trait_asm::convert_trait_header(trait_, abc, constants, out);
                if INDENT_AS3_PCODE {
                    out.unindent();
                }
                out.append("end ; trait");
                out.push();
            }
        }

        out.push();
        out.append("code");
        if INDENT_AS3_PCODE {
            out.indent();
        }
        out.push();
        let mut ip: i32 = 0;
        let mark_offsets = self.code.len() <= LIMIT_OFFSET_MATCHING;

        match export_mode {
            ScriptExportMode::Hex => {
                out.append("#hexdata");
                out.push();
                out.push();
                byte_array_to_hex(out, &self.get_bytes());
            }
            ScriptExportMode::Pcode | ScriptExportMode::PcodeHex => {
                for instruction in &self.code {
                    let addr = instruction.get_address();
                    if export_mode == ScriptExportMode::PcodeHex {
                        out.append("; ");
                        out.append(bytes_to_hex_string(&instruction.get_bytes()));
                        out.push();
                    }
                    if SHOW_ALL_ADDRESSES || important_offsets.contains(&addr) {
                        let label = format!("ofs{}:", format_address(addr));
                        if LABEL_ON_SEPARATE_LINE && INDENT_AS3_PCODE {
                            out.unindent();
                            out.unindent();
                            out.unindent();
                        }
                        out.append(&label);
                        if LABEL_ON_SEPARATE_LINE {
                            out.push();
                            if INDENT_AS3_PCODE {
                                out.indent();
                                out.indent();
                                out.indent();
                            }
                        }
                    }
                    if !instruction.is_ignored() {
                        let _ = mark_offsets;
                        out.append(instruction.to_string_no_address(constants, &[]));
                        out.push();
                        output_map.push(ip);
                    }
                    ip += 1;
                }
            }
            ScriptExportMode::Constants => {
                out.append("Constant export mode is not supported.");
                out.push();
            }
        }
        if INDENT_AS3_PCODE {
            out.unindent();
        }
        out.append("end ; code");
        out.push();
        if let Some(body) = body {
            for exception in &body.exceptions {
                out.append("try");
                out.append(" from ");
                out.append("ofs");
                out.append(format_address(
                    self.nearest_address(i64::from(exception.from_offset)),
                ));
                out.append(" to ");
                out.append("ofs");
                out.append(format_address(
                    self.nearest_address(i64::from(exception.to_offset)),
                ));
                out.append(" target ");
                out.append("ofs");
                out.append(format_address(i64::from(exception.target_offset)));
                out.append(" type ");
                let type_text = if exception.type_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.type_name).unwrap_or(0),
                        &[],
                    )
                };
                out.append(&type_text);
                out.append(" name ");
                let name_text = if exception.variable_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.variable_name).unwrap_or(0),
                        &[],
                    )
                };
                out.append(&name_text);
                out.append(" end");
                out.push();
            }
            if INDENT_AS3_PCODE {
                out.unindent();
            }
            out.append("end ; body");
            out.push();
        }
        if info.is_some() {
            if INDENT_AS3_PCODE {
                out.unindent();
            }
            out.append("end ; method");
            out.push();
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
