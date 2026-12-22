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
/// false, false)` rows as listing lines (no address
/// prefix, no char column).
fn byte_array_to_hex_lines(data: &[u8]) -> Vec<genco_lang_avmasm::Line> {
    data.chunks(8)
        .map(|chunk| {
            let text: String = chunk.iter().fold(String::new(), |mut acc, byte| {
                use core::fmt::Write as _;
                let _ = write!(acc, "{byte:02x} ");
                acc
            });
            genco_lang_avmasm::Line::Keyword(genco_lang_avmasm::KeywordLine::new(
                text.trim_end(),
                "",
            ))
        })
        .collect()
}

/// Arguments for [`to_asm_source_into`].
pub struct ToAsmSourceIntoArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub constants: &'a2 Avm2ConstantPool,
    pub info: Option<&'a3 Method>,
    pub body: Option<&'a4 MethodBody>,
    pub output_map: &'a5 mut Vec<i32>,
    pub export_mode: ScriptExportMode,
    pub out: &'a6 mut genco_lang_avmasm::Tokens,
}

impl Avm2Code {
    /// Java `toASMSource(abc, constants)` convenience
    /// (PCode into a fresh writer).
    #[must_use]
    pub fn to_asm_source(&self, abc: &Rc<Abc>) -> String {
        let constants = Avm2ConstantPool::new(abc.clone());
        let mut out = genco_lang_avmasm::Tokens::new();
        self.to_asm_source_into(ToAsmSourceIntoArgs {
            abc,
            constants: &constants,
            info: None,
            body: None,
            output_map: &mut Vec::new(),
            export_mode: ScriptExportMode::Pcode,
            out: &mut out,
        });
        genco_lang_avmasm::FormatOptions::default()
            .format_file(&out)
            .unwrap_or_default()
    }

    /// Java `toASMSource` writer form.
    pub fn to_asm_source_into(&self, args: ToAsmSourceIntoArgs<'_, '_, '_, '_, '_, '_>) {
        let ToAsmSourceIntoArgs {
            abc,
            constants,
            info,
            body,
            output_map,
            export_mode,
            out,
        } = args;
        let listing = self.method_listing(abc, constants, info, body, output_map, export_mode);
        out.append(listing);
    }

    /// Builds the whole method listing item (labels,
    /// addresses and hex comment lines are caller-supplied
    /// text composed here, per the avmasm crate split).
    fn method_listing(
        &self,
        abc: &Rc<Abc>,
        constants: &Avm2ConstantPool,
        info: Option<&Method>,
        body: Option<&MethodBody>,
        output_map: &mut Vec<i32>,
        export_mode: ScriptExportMode,
    ) -> genco_lang_avmasm::MethodListingItem {
        let header =
            info.map(|method| super::method_asm::method_header_item(method, abc, constants));
        let body_header = body.map(|body| genco_lang_avmasm::BodyHeaderItem {
            max_stack: body.max_stack,
            local_count: body.max_locals,
            init_scope_depth: body.init_scope_depth,
            max_scope_depth: body.max_scope_depth,
        });
        let traits = body.map_or_else(Vec::new, |body| {
            body.traits
                .iter()
                .filter_map(|trait_| super::trait_asm::convert_trait_header(trait_, abc, constants))
                .collect()
        });
        let important_offsets: HashSet<i64> = self.get_important_offsets(body, true);
        let mut code: Vec<genco_lang_avmasm::Line> = Vec::new();
        let mut ip: i32 = 0;
        let mark_offsets = self.code.len() <= LIMIT_OFFSET_MATCHING;
        match export_mode {
            ScriptExportMode::Hex => {
                code.push(genco_lang_avmasm::Line::Keyword(
                    genco_lang_avmasm::KeywordLine::new("#hexdata", ""),
                ));
                code.extend(byte_array_to_hex_lines(&self.get_bytes()));
            }
            ScriptExportMode::Pcode | ScriptExportMode::PcodeHex => {
                for instruction in &self.code {
                    let addr = instruction.get_address();
                    if export_mode == ScriptExportMode::PcodeHex {
                        let hex = bytes_to_hex_string(&instruction.get_bytes());
                        code.push(genco_lang_avmasm::Line::Comment(
                            genco_lang_avmasm::CommentItem::new(&format!(" {hex}")),
                        ));
                    }
                    if SHOW_ALL_ADDRESSES || important_offsets.contains(&addr) {
                        code.push(genco_lang_avmasm::Line::Label(
                            genco_lang_avmasm::LabelItem::new(&format!(
                                "ofs{}:",
                                format_address(addr)
                            )),
                        ));
                    }
                    if !instruction.is_ignored() {
                        let _ = mark_offsets;
                        code.push(genco_lang_avmasm::Line::Instruction(
                            instruction.instruction_item(constants, &[]),
                        ));
                        output_map.push(ip);
                    }
                    ip += 1;
                }
            }
            ScriptExportMode::Constants => {
                code.push(genco_lang_avmasm::Line::Keyword(
                    genco_lang_avmasm::KeywordLine::new(
                        "Constant export mode is not supported.",
                        "",
                    ),
                ));
            }
        }
        let exceptions = body.map_or_else(Vec::new, |body| self.exception_items(constants, body));
        genco_lang_avmasm::MethodListingItem {
            header,
            body: body_header,
            traits,
            code,
            exceptions,
        }
    }

    /// Exception range items (labels are caller text).
    fn exception_items(
        &self,
        constants: &Avm2ConstantPool,
        body: &MethodBody,
    ) -> Vec<genco_lang_avmasm::TryItem> {
        body.exceptions
            .iter()
            .map(|exception| {
                let type_text = if exception.type_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.type_name).unwrap_or(0),
                        &[],
                    )
                };
                let name_text = if exception.variable_name == 0 {
                    "null".to_string()
                } else {
                    multiname_to_string(
                        constants,
                        i32::try_from(exception.variable_name).unwrap_or(0),
                        &[],
                    )
                };
                genco_lang_avmasm::TryItem::new(
                    &format!(
                        "ofs{}",
                        format_address(self.nearest_address(i64::from(exception.from_offset)))
                    ),
                    &format!(
                        "ofs{}",
                        format_address(self.nearest_address(i64::from(exception.to_offset)))
                    ),
                    &format!("ofs{}", format_address(i64::from(exception.target_offset))),
                    &type_text,
                    &name_text,
                )
            })
            .collect()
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
