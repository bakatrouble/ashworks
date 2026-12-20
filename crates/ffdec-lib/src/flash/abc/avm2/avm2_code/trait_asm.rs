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
use crate::flash::abc::avm2::instructions::multiname_render::{
    multiname_to_string, namespace_to_string,
};

use super::method_asm::value_kind_to_asm_string;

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

/// Java `Trait.convertTraitHeader` dispatch, as an
/// avmasm trait header item (`None` for unknown tags,
/// which emit nothing).
#[must_use]
pub fn convert_trait_header(
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
) -> Option<genco_lang_avmasm::TraitHeaderItem> {
    let kind = match trait_.tag() {
        TRAIT_SLOT => genco_lang_avmasm::TraitKind::Slot,
        TRAIT_CONST => genco_lang_avmasm::TraitKind::Const,
        TRAIT_METHOD => genco_lang_avmasm::TraitKind::Method,
        TRAIT_GETTER => genco_lang_avmasm::TraitKind::Getter,
        TRAIT_SETTER => genco_lang_avmasm::TraitKind::Setter,
        TRAIT_FUNCTION => genco_lang_avmasm::TraitKind::Function,
        TRAIT_CLASS => genco_lang_avmasm::TraitKind::Class,
        _ => return None,
    };
    let mut flags = Vec::new();
    if trait_.is_final() {
        flags.push("FINAL".to_string());
    }
    if trait_.is_override() {
        flags.push("OVERRIDE".to_string());
    }
    if trait_.has_metadata() {
        flags.push("METADATA".to_string());
    }
    if trait_.kind & 0x08 != 0 {
        flags.push("0x8".to_string());
    }
    let metadata = metadata_items(trait_, abc, constants);
    let is_slot_const = matches!(
        kind,
        genco_lang_avmasm::TraitKind::Slot | genco_lang_avmasm::TraitKind::Const
    );
    let ty = if is_slot_const {
        Some(multiname_to_string(
            constants,
            i32::try_from(trait_.type_or_target).unwrap_or(0),
            &[],
        ))
    } else {
        None
    };
    let value = if is_slot_const && trait_.value_kind != 0 {
        Some(value_kind_to_asm_string(
            constants,
            abc,
            trait_.value,
            trait_.value_kind,
        ))
    } else {
        None
    };
    let class = class_info(trait_, abc, constants, kind);
    Some(genco_lang_avmasm::TraitHeaderItem {
        kind,
        name: multiname_to_string(constants, i32::try_from(trait_.name).unwrap_or(0), &[]),
        flags,
        metadata,
        slot_or_disp: trait_.slot_or_disp,
        ty,
        value,
        class,
    })
}

/// Metadata item operand text (`None` renders `null`).
fn metadata_value_text(constants: &Avm2ConstantPool, index: u32) -> Option<String> {
    if index == 0 {
        None
    } else {
        Some(constants.get_string(i32::try_from(index).unwrap_or(0)))
    }
}

/// Metadata blocks for a trait (empty without
/// metadata).
fn metadata_items(
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
) -> Vec<genco_lang_avmasm::TraitMetadata> {
    if !trait_.has_metadata() {
        return Vec::new();
    }
    trait_
        .metadata
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|index| {
            let resolved = usize::try_from(index)
                .ok()
                .and_then(|metadata_index| abc.metadata.get(metadata_index));
            let name_index = resolved.map_or(0, |metadata| metadata.name);
            let items = resolved.map_or_else(Vec::new, |metadata| {
                metadata
                    .keys
                    .iter()
                    .zip(metadata.values.iter())
                    .map(|(key, value)| {
                        (
                            metadata_value_text(constants, *key),
                            metadata_value_text(constants, *value),
                        )
                    })
                    .collect()
            });
            genco_lang_avmasm::TraitMetadata {
                name: constants.get_string(i32::try_from(name_index).unwrap_or(0)),
                items,
            }
        })
        .collect()
}

/// Instance block for a class trait.
fn class_info(
    trait_: &Trait,
    abc: &Abc,
    constants: &Avm2ConstantPool,
    kind: genco_lang_avmasm::TraitKind,
) -> Option<genco_lang_avmasm::ClassInfo> {
    if kind != genco_lang_avmasm::TraitKind::Class {
        return None;
    }
    usize::try_from(trait_.type_or_target)
        .ok()
        .and_then(|index| abc.instances.get(index))
        .map(|instance| {
            let flag_labels: [(u8, &str); 5] = [
                (CLASS_SEALED, "SEALED"),
                (CLASS_FINAL, "FINAL"),
                (CLASS_INTERFACE, "INTERFACE"),
                (CLASS_PROTECTEDNS, "PROTECTEDNS"),
                (CLASS_NON_NULLABLE, "NON_NULLABLE"),
            ];
            genco_lang_avmasm::ClassInfo {
                instance: multiname_to_string(
                    constants,
                    i32::try_from(instance.name).unwrap_or(0),
                    &[],
                ),
                super_name: multiname_to_string(
                    constants,
                    i32::try_from(instance.super_name).unwrap_or(0),
                    &[],
                ),
                implements: instance
                    .interfaces
                    .iter()
                    .map(|iface| {
                        multiname_to_string(constants, i32::try_from(*iface).unwrap_or(0), &[])
                    })
                    .collect(),
                flags: flag_labels
                    .into_iter()
                    .filter(|(bit, _label)| instance.flags & *bit == *bit)
                    .map(|(_bit, label)| label.to_string())
                    .collect(),
                protected_ns: if instance.flags & CLASS_PROTECTEDNS == CLASS_PROTECTEDNS {
                    Some(namespace_to_string(
                        constants,
                        i32::try_from(instance.protected_ns).unwrap_or(0),
                    ))
                } else {
                    None
                },
            }
        })
}
