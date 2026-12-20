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
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;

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
    writer: &mut GraphTextWriter,
) {
    match trait_.tag() {
        TRAIT_METHOD => {
            convert_common_header_flags("method", trait_, abc, constants, writer);
            writer.new_line();
            writer.append("dispid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::DispId,
            );
            writer.new_line();
        }
        TRAIT_GETTER => {
            convert_common_header_flags("getter", trait_, abc, constants, writer);
            writer.new_line();
            writer.append("dispid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::DispId,
            );
            writer.new_line();
        }
        TRAIT_SETTER => {
            convert_common_header_flags("setter", trait_, abc, constants, writer);
            writer.new_line();
            writer.append("dispid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::DispId,
            );
            writer.new_line();
        }
        TRAIT_FUNCTION => {
            convert_common_header_flags("function", trait_, abc, constants, writer);
            writer.new_line();
            writer.append("slotid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::SlotId,
            );
            writer.new_line();
        }
        TRAIT_CLASS => {
            convert_common_header_flags("class", trait_, abc, constants, writer);
            writer.new_line();
            writer.append("slotid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::SlotId,
            );
            writer.new_line();
            writer.append("class");
            writer.new_line();
            writer.indent();
            convert_class_instance_header(trait_, abc, constants, writer);
            writer.unindent();
            writer.append("end ; class");
            writer.new_line();
        }
        TRAIT_SLOT | TRAIT_CONST => {
            let kind_name = if trait_.tag() == TRAIT_CONST {
                "const"
            } else {
                "slot"
            };
            convert_common_header_flags(kind_name, trait_, abc, constants, writer);
            writer.new_line();
            writer.append("slotid ");
            writer.hilight_special(
                &trait_.slot_or_disp.to_string(),
                HighlightSpecialType::SlotId,
            );
            writer.new_line();
            writer.append("type ");
            writer.hilight_special(
                &multiname_to_string(
                    constants,
                    i32::try_from(trait_.type_or_target).unwrap_or(0),
                    &[],
                ),
                HighlightSpecialType::TraitTypeName,
            );
            writer.new_line();
            if trait_.value_kind != 0 {
                writer.append("value ");
                writer.hilight_special(
                    &value_kind_to_asm_string(constants, abc, trait_.value, trait_.value_kind),
                    HighlightSpecialType::TraitValue,
                );
                writer.new_line();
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
    writer: &mut GraphTextWriter,
) {
    let Some(instance) = usize::try_from(trait_.type_or_target)
        .ok()
        .and_then(|index| abc.instances.get(index))
    else {
        return;
    };
    writer.append("instance ");
    writer.hilight_special(
        &multiname_to_string(constants, i32::try_from(instance.name).unwrap_or(0), &[]),
        HighlightSpecialType::InstanceName,
    );
    writer.new_line();
    writer.indent();
    writer.append("extends ");
    writer.hilight_special(
        &multiname_to_string(
            constants,
            i32::try_from(instance.super_name).unwrap_or(0),
            &[],
        ),
        HighlightSpecialType::Extends,
    );
    writer.new_line();
    for iface in &instance.interfaces {
        writer.append("implements ");
        writer.hilight_special(
            &multiname_to_string(constants, i32::try_from(*iface).unwrap_or(0), &[]),
            HighlightSpecialType::Implements,
        );
        writer.new_line();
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
            writer.append("flag ");
            writer.append(label);
            writer.new_line();
        }
    }
    if instance.flags & CLASS_PROTECTEDNS == CLASS_PROTECTEDNS {
        writer.append("protectedns ");
        writer.hilight_special(
            &namespace_to_string(constants, i32::try_from(instance.protected_ns).unwrap_or(0)),
            HighlightSpecialType::ProtectedNs,
        );
        writer.new_line();
    }
    writer.unindent();
    writer.append("end ; instance");
    writer.new_line();
}

/// Java `Trait.convertCommonHeaderFlags`.
fn convert_common_header_flags(
    trait_type: &str,
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    writer: &mut GraphTextWriter,
) {
    writer.append("trait ");
    writer.hilight_special(trait_type, HighlightSpecialType::TraitType);
    writer.append(" ");
    writer.hilight_special(
        &multiname_to_string(constants, i32::try_from(trait_.name).unwrap_or(0), &[]),
        HighlightSpecialType::TraitName,
    );
    if INDENT_AS3_PCODE {
        writer.indent();
    }
    if trait_.is_final() {
        writer.new_line();
        writer.append("flag ");
        writer.hilight_special("FINAL", HighlightSpecialType::AttrFinal);
    }
    if trait_.is_override() {
        writer.new_line();
        writer.append("flag ");
        writer.hilight_special("OVERRIDE", HighlightSpecialType::AttrOverride);
    }
    if trait_.has_metadata() {
        writer.new_line();
        writer.append("flag ");
        writer.hilight_special("METADATA", HighlightSpecialType::AttrMetadata);
    }
    if trait_.kind & 0x08 != 0 {
        writer.new_line();
        writer.append("flag ");
        writer.hilight_special("0x8", HighlightSpecialType::Attr0x8);
    }
    if trait_.has_metadata() {
        let metadata_indexes: Vec<u32> = trait_.metadata.clone().unwrap_or_default();
        for m in metadata_indexes {
            writer.new_line();
            writer.append("metadata ");
            writer.append("\"");
            let metadata_name_index = usize::try_from(m)
                .ok()
                .and_then(|index| abc.metadata.get(index))
                .map_or(0, |metadata| metadata.name);
            writer.append(&escape_pcode_string(
                &constants.get_string(i32::try_from(metadata_name_index).unwrap_or(0)),
            ));
            writer.append("\"");
            if INDENT_AS3_PCODE {
                writer.indent();
            }
            writer.new_line();
            if let Some(metadata) = usize::try_from(m)
                .ok()
                .and_then(|index| abc.metadata.get(index))
            {
                for (key, val) in metadata.keys.iter().zip(metadata.values.iter()) {
                    writer.append("item ");
                    append_metadata_value(constants, *key, writer);
                    writer.append(" ");
                    append_metadata_value(constants, *val, writer);
                    writer.new_line();
                }
            }
            if INDENT_AS3_PCODE {
                writer.unindent();
            }
            writer.append("end ; metadata");
        }
    }
}

/// Metadata item operand (Java inline null/quoted arms).
fn append_metadata_value(constants: &Avm2ConstantPool, index: u32, writer: &mut GraphTextWriter) {
    if index == 0 {
        writer.append("null");
    } else {
        writer.append("\"");
        writer.append(&escape_pcode_string(
            &constants.get_string(i32::try_from(index).unwrap_or(0)),
        ));
        writer.append("\"");
    }
}
