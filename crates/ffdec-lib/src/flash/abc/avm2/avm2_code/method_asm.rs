// SPDX-License-Identifier: LGPL-3.0-or-later
//! `MethodInfo.toASMSource` header rendering
//! (layout split of `asm_source`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Method, MethodBody};

use super::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::abc::types::traits::trait_convert::value_kind_as_string;
use crate::flash::ecma::number_to_string;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;
use crate::graph::dotted_chain::DottedChain;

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

/// Printable parameter name (Java `MethodInfo.getParamStr`,
/// MethodInfo.java:358-361: debug/param names print via
/// `IdentifiersDeobfuscation.printIdentifier`; the SWF map
/// lookup degrades to the scratch-set form here).
fn printable_param_name(name: &str) -> String {
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    crate::flash::identifiers_deobfuscation::print::print_identifier(
        None,
        &mut used,
        true,
        name,
        &[],
    )
}

/// Method flag bits (Java `MethodInfo`).
const FLAG_NEED_REST: u8 = 0x04;
const FLAG_HAS_OPTIONAL: u8 = 0x08;
const FLAG_HAS_PARAMNAMES: u8 = 0x80;

/// Return type raw name (Java
/// `getReturnTypeRaw`).
#[must_use]
pub fn return_type_raw(
    constants: &Avm2ConstantPool,
    method: &Method,
    fully_qualified_names: &[DottedChain],
) -> String {
    if method.return_type == 0 {
        return String::from("*");
    }
    let index = i32::try_from(method.return_type).unwrap_or(0);
    let is_typename = constants.get_multiname(index).is_some_and(|multiname| {
        matches!(
            multiname,
            ash_abc_core::constant_pool::Multiname::TypeName { .. }
        )
    });
    if !is_typename {
        let name_index = constants.multiname_name_index(index);
        if name_index > 0 && constants.get_string(name_index) == "void" {
            return String::from("void");
        }
    }
    constants.multiname_get_name(index, &HashSet::new(), fully_qualified_names, false, true)
}

/// Writes the return type (Java
/// `getReturnTypeStr`).
pub fn write_return_type_str(
    writer: &mut GraphTextWriter,
    constants: &Avm2ConstantPool,
    method: &Method,
    fully_qualified_names: &[DottedChain],
) {
    let rname = return_type_raw(constants, method, fully_qualified_names);
    writer.hilight_special(&rname, HighlightSpecialType::Returns);
}

/// One parameter signature fragment (name/type/default).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamSpec {
    /// Parameter name (rest parameters carry the `... ` prefix).
    pub name: String,
    /// Declared type text (`None` for rest).
    pub ty: Option<String>,
    /// Optional default expression.
    pub default: Option<String>,
}

/// Parameter specs for a method (Java `getParamStr` data; the
/// old writer and the genco declaration builder share this).
#[must_use]
pub fn method_param_specs(
    constants: &Avm2ConstantPool,
    abc: &Rc<Abc>,
    method: &Method,
    body: Option<&MethodBody>,
    fully_qualified_names: &[DottedChain],
) -> Vec<ParamSpec> {
    let debug_names: HashMap<i32, String> = body.map_or_else(HashMap::new, |method_body| {
        let code = Avm2Code::from_code_bytes(&method_body.code, Some(method_body));
        code.get_local_reg_names_from_debug(abc, method_body.max_locals.cast_signed())
    });
    let has_debug = !debug_names.is_empty();
    let mut specs = Vec::with_capacity(method.params.len() + 1);
    for (index, param_type) in method.params.iter().enumerate() {
        let reg = i32::try_from(index + 1).unwrap_or(i32::MAX);
        let param_name = printable_param_name(&if has_debug {
            debug_names
                .get(&reg)
                .cloned()
                .unwrap_or_else(|| format!("param{}", index + 1))
        } else if method.flags & FLAG_HAS_PARAMNAMES != 0
            && method
                .param_names
                .get(index)
                .is_some_and(|name_index| *name_index != 0)
        {
            let name_index = i32::try_from(method.param_names[index]).unwrap_or(0);
            constants.get_string(name_index)
        } else {
            format!("param{}", index + 1)
        });
        let ty = if *param_type == 0 {
            String::from("*")
        } else {
            constants.multiname_get_name(
                i32::try_from(*param_type).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            )
        };
        let default = if method.flags & FLAG_HAS_OPTIONAL != 0 && !method.optional.is_empty() {
            let offset = method.params.len().saturating_sub(method.optional.len());
            if index >= offset {
                method
                    .optional
                    .get(index - offset)
                    .map(|(value_index, kind)| {
                        value_kind_as_string(constants, abc, *value_index, *kind)
                    })
            } else {
                None
            }
        } else {
            None
        };
        specs.push(ParamSpec {
            name: param_name,
            ty: Some(ty),
            default,
        });
    }
    if method.flags & FLAG_NEED_REST != 0 {
        let rest_reg = i32::try_from(method.params.len() + 1).unwrap_or(i32::MAX);
        let rest_name = debug_names
            .get(&rest_reg)
            .cloned()
            .unwrap_or_else(|| String::from("rest"));
        specs.push(ParamSpec {
            name: format!("... {}", printable_param_name(&rest_name)),
            ty: None,
            default: None,
        });
    }
    specs
}

/// Writes the parameter list (Java
/// `getParamStr`). Highlight declaration data
/// is dropped (port-wide); Configuration
/// stand-ins at assumed shipped defaults
/// (`paramNamesEnable`, debug names on).
pub fn write_param_str(
    writer: &mut GraphTextWriter,
    constants: &Avm2ConstantPool,
    abc: &Rc<Abc>,
    method: &Method,
    body: Option<&MethodBody>,
    fully_qualified_names: &[DottedChain],
) {
    let debug_names: HashMap<i32, String> = body.map_or_else(HashMap::new, |method_body| {
        let code = Avm2Code::from_code_bytes(&method_body.code, Some(method_body));
        code.get_local_reg_names_from_debug(abc, method_body.max_locals.cast_signed())
    });
    let has_debug = !debug_names.is_empty();

    for (index, param_type) in method.params.iter().enumerate() {
        if index > 0 {
            writer.append(", ");
        }
        let reg = i32::try_from(index + 1).unwrap_or(i32::MAX);
        let param_name = printable_param_name(&if has_debug {
            debug_names
                .get(&reg)
                .cloned()
                .unwrap_or_else(|| format!("param{}", index + 1))
        } else if method.flags & FLAG_HAS_PARAMNAMES != 0
            && method
                .param_names
                .get(index)
                .is_some_and(|name_index| *name_index != 0)
        {
            let name_index = i32::try_from(method.param_names[index]).unwrap_or(0);
            constants.get_string(name_index)
        } else {
            format!("param{}", index + 1)
        });
        writer.hilight_special(&param_name, HighlightSpecialType::ParamName);
        writer.append(":");
        if *param_type == 0 {
            writer.hilight_special("*", HighlightSpecialType::Param);
        } else {
            let type_name = constants.multiname_get_name(
                i32::try_from(*param_type).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            );
            writer.hilight_special(&type_name, HighlightSpecialType::Param);
        }
        if method.flags & FLAG_HAS_OPTIONAL != 0 && !method.optional.is_empty() {
            let offset = method.params.len().saturating_sub(method.optional.len());
            if index >= offset
                && let Some((value_index, kind)) = method.optional.get(index - offset)
            {
                writer.append(" = ");
                let rendered = value_kind_as_string(constants, abc, *value_index, *kind);
                writer.hilight_special(&rendered, HighlightSpecialType::Optional);
            }
        }
    }
    if method.flags & FLAG_NEED_REST != 0 {
        if !method.params.is_empty() {
            writer.append(", ");
        }
        writer.append("... ");
        let rest_reg = i32::try_from(method.params.len() + 1).unwrap_or(i32::MAX);
        let rest_name = debug_names
            .get(&rest_reg)
            .cloned()
            .unwrap_or_else(|| String::from("rest"));
        writer.hilight_special(
            &printable_param_name(&rest_name),
            HighlightSpecialType::FlagNeedRest,
        );
    }
}
