// SPDX-License-Identifier: LGPL-3.0-or-later
//! `MethodInfo.toASMSource` header rendering
//! (layout split of `asm_source`).

use abc::structured::{Abc, Method};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::ecma::number_to_string;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;

use crate::flash::abc::avm2::instructions::multiname_render::multiname_to_string;

/// Java `ValueKind.toASMString` over an in-tree
/// optional pair (value index, kind byte).
#[must_use]
pub fn value_kind_to_asm_string(
    constants: &Avm2ConstantPool,
    abc: &Abc,
    value_index: u32,
    kind: u8,
) -> String {
    let idx = i32::try_from(value_index).unwrap_or(0);
    match kind {
        0x03 => format!("Integer({})", constants.get_int(idx)),
        0x04 => format!("UInteger({})", constants.get_uint(idx)),
        0x06 => format!("Double({})", number_to_string(constants.get_double(idx))),
        0x02 => {
            if abc.minor >= 17 {
                format!("Decimal({})", constants.get_decimal(idx))
            } else {
                format!(
                    "Float({})",
                    number_to_string(f64::from(constants.get_float(idx)))
                )
            }
        }
        0x0d => {
            let f4 = constants.get_float4(idx);
            format!(
                "Float4({}, {}, {}, {})",
                number_to_string(f64::from(f4[0])),
                number_to_string(f64::from(f4[1])),
                number_to_string(f64::from(f4[2])),
                number_to_string(f64::from(f4[3]))
            )
        }
        0x01 => format!(
            "Utf8(\"{}\")",
            escape_pcode_string(&constants.get_string(idx))
        ),
        0x0b => "True()".to_string(),
        0x0a => "False()".to_string(),
        0x0c => "Null()".to_string(),
        0x00 => "Undefined()".to_string(),
        _ => "?".to_string(),
    }
}

/// Java `MethodInfo.toASMSource`.
pub fn method_to_asm_source(
    method: &Method,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    writer: &mut GraphTextWriter,
) {
    writer.append("name ");
    if method.name == 0 {
        writer.hilight_special("null", HighlightSpecialType::MethodName);
    } else {
        let name = constants.get_string(i32::try_from(method.name).unwrap_or(0));
        writer.hilight_special(
            &format!("\"{}\"", escape_action_script_string(&name)),
            HighlightSpecialType::MethodName,
        );
    }
    writer.new_line();
    let flags: [(u8, &str, HighlightSpecialType); 8] = [
        (32, "NATIVE", HighlightSpecialType::FlagNative),
        (8, "HAS_OPTIONAL", HighlightSpecialType::FlagHasOptional),
        (
            128,
            "HAS_PARAM_NAMES",
            HighlightSpecialType::FlagHasParamNames,
        ),
        (16, "IGNORE_REST", HighlightSpecialType::FlagIgnoreRest),
        (
            2,
            "NEED_ACTIVATION",
            HighlightSpecialType::FlagNeedActivation,
        ),
        (1, "NEED_ARGUMENTS", HighlightSpecialType::FlagNeedArguments),
        (4, "NEED_REST", HighlightSpecialType::FlagNeedRest),
        (64, "SET_DXNS", HighlightSpecialType::FlagSetDxns),
    ];
    for (bit, label, kind) in flags {
        if method.flags & bit == bit {
            writer.append("flag ");
            writer.hilight_special(label, kind);
            writer.new_line();
        }
    }
    for (p, param_type) in method.params.iter().enumerate() {
        writer.append("param ");
        writer.hilight_special_with_value(
            &multiname_to_string(constants, i32::try_from(*param_type).unwrap_or(0), &[]),
            HighlightSpecialType::Param,
            &p.to_string(),
        );
        writer.new_line();
    }
    if method.flags & 128 != 0 {
        for param_name in &method.param_names {
            writer.append("paramname ");
            if *param_name == 0 {
                writer.append("null");
            } else {
                writer.append("\"");
                writer.append(&constants.get_string(i32::try_from(*param_name).unwrap_or(0)));
                writer.append("\"");
            }
            writer.new_line();
        }
    }
    if method.flags & 8 != 0 {
        for (i, (value_index, kind)) in method.optional.iter().enumerate() {
            writer.append("optional ");
            writer.hilight_special_with_value(
                &value_kind_to_asm_string(constants, abc, *value_index, *kind),
                HighlightSpecialType::Optional,
                &i.to_string(),
            );
            writer.new_line();
        }
    }
    writer.append("returns ");
    writer.hilight_special(
        &multiname_to_string(
            constants,
            i32::try_from(method.return_type).unwrap_or(0),
            &[],
        ),
        HighlightSpecialType::Returns,
    );
    writer.new_line();
}
