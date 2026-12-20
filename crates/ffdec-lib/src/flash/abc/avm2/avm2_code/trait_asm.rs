// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `Trait.convertTraitHeader` and its
//! subclass overrides (`TraitSlotConst`,
//! `TraitMethodGetterSetter`, `TraitFunction`,
//! `TraitClass`) plus `Trait.convertCommonHeaderFlags`
//! for ASM/PCode export, dispatched on the in-tree
//! trait tag.
//!
//! Documented deviations:
//! - `Configuration.indentAs3PCode` is read at its
//!   shipped default `true` (same stand-in as
//!   `asm_source`).
//! - Out-of-range instance/metadata indexes render
//!   empty/skipped sections instead of throwing
//!   (Java `IndexOutOfBoundsException` stance taken
//!   by the ASM slice generally).
//! - Metadata key/value pairs are zipped (Java
//!   indexes `values[i]` by key position).
//! - Unknown trait tags (no Java subclass) emit
//!   nothing.

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::abc::avm2::instructions::multiname_render::{
    multiname_to_string, namespace_to_string,
};

use super::method_asm::value_kind_to_asm_string;

/// Shipped `Configuration.indentAs3PCode` default.
const INDENT_AS3_PCODE: bool = true;

/// Trait tags (Java `Trait.TRAIT_*`).
const TRAIT_SLOT: u8 = 0;
const TRAIT_METHOD: u8 = 1;
const TRAIT_GETTER: u8 = 2;
const TRAIT_SETTER: u8 = 3;
const TRAIT_CLASS: u8 = 4;
const TRAIT_FUNCTION: u8 = 5;
const TRAIT_CONST: u8 = 6;

/// Instance flag bits (Java `InstanceInfo.CLASS_*`).
const CLASS_SEALED: u8 = 1;
const CLASS_FINAL: u8 = 2;
const CLASS_INTERFACE: u8 = 4;
const CLASS_PROTECTEDNS: u8 = 8;
const CLASS_NON_NULLABLE: u8 = 16;

/// Java `Trait.convertTraitHeader` dispatch.
pub fn convert_trait_header(
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    out: &mut genco_lang_as3::Tokens,
) {
    match trait_.tag() {
        TRAIT_METHOD => {
            convert_common_header_flags("method", trait_, abc, constants, out);
            out.push();
            out.append("dispid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
        }
        TRAIT_GETTER => {
            convert_common_header_flags("getter", trait_, abc, constants, out);
            out.push();
            out.append("dispid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
        }
        TRAIT_SETTER => {
            convert_common_header_flags("setter", trait_, abc, constants, out);
            out.push();
            out.append("dispid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
        }
        TRAIT_FUNCTION => {
            convert_common_header_flags("function", trait_, abc, constants, out);
            out.push();
            out.append("slotid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
        }
        TRAIT_CLASS => {
            convert_common_header_flags("class", trait_, abc, constants, out);
            out.push();
            out.append("slotid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
            out.append("class");
            out.push();
            out.indent();
            convert_class_instance_header(trait_, abc, constants, out);
            out.unindent();
            out.append("end ; class");
            out.push();
        }
        TRAIT_SLOT | TRAIT_CONST => {
            let kind_name = if trait_.tag() == TRAIT_CONST {
                "const"
            } else {
                "slot"
            };
            convert_common_header_flags(kind_name, trait_, abc, constants, out);
            out.push();
            out.append("slotid ");
            out.append(trait_.slot_or_disp.to_string());
            out.push();
            out.append("type ");
            out.append(multiname_to_string(
                constants,
                i32::try_from(trait_.type_or_target).unwrap_or(0),
                &[],
            ));
            out.push();
            if trait_.value_kind != 0 {
                out.append("value ");
                out.append(value_kind_to_asm_string(
                    constants,
                    abc,
                    trait_.value,
                    trait_.value_kind,
                ));
                out.push();
            }
        }
        _ => {}
    }
}

/// Java `TraitClass.convertTraitHeader` instance block
/// (writer is already indented one level past `class`).
fn convert_class_instance_header(
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    out: &mut genco_lang_as3::Tokens,
) {
    let Some(instance) = usize::try_from(trait_.type_or_target)
        .ok()
        .and_then(|index| abc.instances.get(index))
    else {
        return;
    };
    out.append("instance ");
    out.append(multiname_to_string(
        constants,
        i32::try_from(instance.name).unwrap_or(0),
        &[],
    ));
    out.push();
    out.indent();
    out.append("extends ");
    out.append(multiname_to_string(
        constants,
        i32::try_from(instance.super_name).unwrap_or(0),
        &[],
    ));
    out.push();
    for iface in &instance.interfaces {
        out.append("implements ");
        out.append(multiname_to_string(
            constants,
            i32::try_from(*iface).unwrap_or(0),
            &[],
        ));
        out.push();
    }
    let flags: [(u8, &str); 5] = [
        (CLASS_SEALED, "SEALED"),
        (CLASS_FINAL, "FINAL"),
        (CLASS_INTERFACE, "INTERFACE"),
        (CLASS_PROTECTEDNS, "PROTECTEDNS"),
        (CLASS_NON_NULLABLE, "NON_NULLABLE"),
    ];
    for (bit, label) in flags {
        if instance.flags & bit == bit {
            out.append("flag ");
            out.append(label);
            out.push();
        }
    }
    if instance.flags & CLASS_PROTECTEDNS == CLASS_PROTECTEDNS {
        out.append("protectedns ");
        out.append(namespace_to_string(
            constants,
            i32::try_from(instance.protected_ns).unwrap_or(0),
        ));
        out.push();
    }
    out.unindent();
    out.append("end ; instance");
    out.push();
}

/// Java `Trait.convertCommonHeaderFlags`.
fn convert_common_header_flags(
    trait_type: &str,
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    out: &mut genco_lang_as3::Tokens,
) {
    out.append("trait ");
    out.append(trait_type);
    out.append(" ");
    out.append(multiname_to_string(
        constants,
        i32::try_from(trait_.name).unwrap_or(0),
        &[],
    ));
    if INDENT_AS3_PCODE {
        out.indent();
    }
    if trait_.is_final() {
        out.push();
        out.append("flag ");
        out.append("FINAL");
    }
    if trait_.is_override() {
        out.push();
        out.append("flag ");
        out.append("OVERRIDE");
    }
    if trait_.has_metadata() {
        out.push();
        out.append("flag ");
        out.append("METADATA");
    }
    if trait_.kind & 0x08 != 0 {
        out.push();
        out.append("flag ");
        out.append("0x8");
    }
    if trait_.has_metadata() {
        let metadata_indexes: Vec<u32> = trait_.metadata.clone().unwrap_or_default();
        for m in metadata_indexes {
            out.push();
            out.append("metadata ");
            out.append("\"");
            let metadata_name_index = usize::try_from(m)
                .ok()
                .and_then(|index| abc.metadata.get(index))
                .map_or(0, |metadata| metadata.name);
            out.append(escape_pcode_string(
                &constants.get_string(i32::try_from(metadata_name_index).unwrap_or(0)),
            ));
            out.append("\"");
            if INDENT_AS3_PCODE {
                out.indent();
            }
            out.push();
            if let Some(metadata) = usize::try_from(m)
                .ok()
                .and_then(|index| abc.metadata.get(index))
            {
                for (key, val) in metadata.keys.iter().zip(metadata.values.iter()) {
                    out.append("item ");
                    append_metadata_value(constants, *key, out);
                    out.append(" ");
                    append_metadata_value(constants, *val, out);
                    out.push();
                }
            }
            if INDENT_AS3_PCODE {
                out.unindent();
            }
            out.append("end ; metadata");
        }
    }
}

/// Metadata item operand (Java inline null/quoted arms).
fn append_metadata_value(
    constants: &Avm2ConstantPool,
    index: u32,
    out: &mut genco_lang_as3::Tokens,
) {
    if index == 0 {
        out.append("null");
    } else {
        out.append("\"");
        out.append(escape_pcode_string(
            &constants.get_string(i32::try_from(index).unwrap_or(0)),
        ));
        out.append("\"");
    }
}
