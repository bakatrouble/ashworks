// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of Trait AS conversion helpers over in-tree
//! `ash_abc_core::structured::Trait`; deviations: SkinPart/API metadata
//! synthesis deferred, identity identifier printing, highlight
//! calls dropped (emitted text unchanged).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_constant_pool::namespace_kind_to_prefix;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;
use crate::graph::dotted_chain::DottedChain;

/// `GraphTextWriter.TRAIT_SCRIPT_INITIALIZER`.
pub const TRAIT_SCRIPT_INITIALIZER: i32 = -3;
/// Metadata name skipped by `getMetaData`.
pub const METADATA_DEFINITION: &str = "__go_to_definition_help";
/// Metadata name skipped by `getMetaData`.
pub const METADATA_CTOR_DEFINITION: &str = "__go_to_ctor_definition_help";

pub mod class_trait;
pub mod decl_tokens;
pub mod dependencies;
pub mod method_infos;
pub mod method_trait;
pub mod namespaces;
pub mod script_pack;
pub mod traps;
pub mod value_kind;
pub mod write_imports;

pub use class_trait::{
    TraitKindFilter, class_trait_to_string, embed_lines_by_class, swf_metadata_line_by_class,
    traits_to_string, write_class_header,
};
pub use dependencies::{trait_get_dependencies, trait_package, traits_get_dependencies};
pub use method_infos::{global_trait_id, trait_get_method_infos, traits_get_method_infos};
pub use method_trait::{function_trait_to_string, method_trait_to_string};
pub use namespaces::GeneratedNamespaces;
pub use script_pack::{ScriptPack, script_packs};
pub use traps::{trait_remove_traps, traits_remove_traps};
pub use value_kind::{is_namespace_value_kind, value_kind_as_string};
pub use write_imports::{BUILTIN_CLASSES, ImportBlock, write_imports};

/// Metadata table (Java `getMetaDataTable`
/// without the SkinPart synthesis).
#[must_use]
pub fn get_metadata_table(
    abc: &Abc,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
) -> Vec<(String, Vec<(String, String)>)> {
    let mut result: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let Some(metadata) = &trait_.metadata else {
        return result;
    };
    for index in metadata {
        let Some(entry) = abc
            .metadata
            .get(usize::try_from(*index).unwrap_or(usize::MAX))
        else {
            continue;
        };
        let name = pool.get_string(i32::try_from(entry.name).unwrap_or(0));
        let mut data: Vec<(String, String)> = Vec::new();
        for (key_index, value_index) in entry.keys.iter().zip(entry.values.iter()) {
            data.push((
                pool.get_string(i32::try_from(*key_index).unwrap_or(0)),
                pool.get_string(i32::try_from(*value_index).unwrap_or(0)),
            ));
        }
        result.push((name, data));
    }
    result
}

/// Writes metadata lines (Java `getMetaData`
/// minus API-version lines).
pub fn write_meta_data(
    writer: &mut GraphTextWriter,
    abc: &Abc,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
) {
    for (name, data) in get_metadata_table(abc, pool, trait_) {
        if name == METADATA_DEFINITION || name == METADATA_CTOR_DEFINITION {
            continue;
        }
        writer.append("[");
        // Java getMetaData (Trait.java:640-650):
        // name and keys print via `printIdentifier`.
        writer.append(
            &crate::flash::identifiers_deobfuscation::print::print_identifier_detached(true, &name),
        );
        if !data.is_empty() {
            writer.append("(");
            for (position, (key, value)) in data.iter().enumerate() {
                if position > 0 {
                    writer.append(",");
                }
                if !key.is_empty() {
                    writer.append(
                        &crate::flash::identifiers_deobfuscation::print::print_identifier_detached(
                            true, key,
                        ),
                    );
                    writer.append("=");
                }
                writer.append("\"");
                writer.append(&escape_action_script_string(value));
                writer.append("\"");
            }
            writer.append(")");
        }
        writer.append("]");
        writer.new_line();
    }
}

/// Simple namespace kind of a trait name
/// multiname (0 when none).
fn simple_ns_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

/// Private-namespace adjustment (Java
/// `getModifiers` private branch): same-as-class
/// (or script-level) private resolves to
/// package-internal. API-versioned namespace
/// sets deferred to the plain index.
fn resolve_private_kind(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
    kind: i32,
    class_index: i32,
) -> i32 {
    if kind != 5 {
        return kind;
    }
    if class_index == -1 {
        return 23;
    }
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let Some(instance) = abc
        .instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
    else {
        return kind;
    };
    let class_ns = pool.multiname_namespace_index(i32::try_from(instance.name).unwrap_or(0));
    if class_ns == pool.multiname_namespace_index(name_index) {
        23
    } else {
        kind
    }
}

/// Writes modifiers (Java `getModifiers` core;
/// custom-namespace resolution via the pool,
/// generated namespaces deferred).
#[expect(
    clippy::too_many_arguments,
    reason = "Java getModifiers arity mirrors the upstream signature"
)]
pub fn write_modifiers(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
    is_static: bool,
    inside_interface: bool,
    class_index: i32,
    script_index: i32,
) {
    if trait_.is_final() && !is_static {
        writer.append("final ");
    }
    if trait_.is_override() {
        writer.append("override ");
    }
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let dc = pool.find_custom_ns_of_multiname(name_index, class_index, script_index);
    let dc_name = dc.as_ref().and_then(|chain| {
        if chain.is_empty() {
            None
        } else {
            Some(chain.get_last().to_string())
        }
    });
    let nskind = simple_ns_kind(pool, trait_);
    if inside_interface {
        // no namespace identifier
    } else if nskind == 8 && dc_name.is_none() {
        // §§namespace("...")
        writer.append("§§namespace(\"");
        if let Some(simple) = pool.multiname_simple_namespace_name(name_index) {
            writer.append(&escape_action_script_string(&simple.to_raw_string()));
        }
        writer.append("\") ");
    } else if let Some(nsname) = &dc_name {
        if !nsname.is_empty() {
            writer.append(nsname);
            writer.append(" ");
        }
    } else if nskind != 0 {
        let kind = resolve_private_kind(abc, pool, trait_, nskind, class_index);
        if !(class_index == -1 && kind == 23)
            && let Some(prefix) = namespace_kind_to_prefix(kind)
            && !prefix.is_empty()
        {
            writer.append(prefix);
            writer.append(" ");
        }
    }
    if is_static
        && class_index > -1
        && !(trait_.tag() == 0 && is_namespace_value_kind(trait_.value_kind))
    {
        writer.append("static ");
    }
}

/// Prints an assigned initializer value (Java
/// `getValueStr` assigned branch; highlight
/// start/end calls dropped).
#[expect(
    clippy::too_many_arguments,
    reason = "Java LocalData.create arity mirrors the upstream factory"
)]
fn write_assigned_value(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    assignment: &crate::flash::abc::types::assigned_value::AssignedValueIr,
    swf_version: i32,
    class_index: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
) {
    let mut generated =
        crate::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces::new();
    let tokens = decl_tokens::items::assigned_value_tokens(
        abc,
        abc_index,
        assignment,
        swf_version,
        class_index,
        script_index,
        fully_qualified_names,
        &mut generated,
    );
    crate::ir::tokens::write_tokens(writer, &tokens);
}

/// Slot/const trait AS conversion (Java
/// `TraitSlotConst.toString` core).
#[expect(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
pub fn slot_const_to_string(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
) {
    let pool = Avm2ConstantPool::new(abc.clone());
    write_meta_data(writer, abc, &pool, trait_);
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let mut show_modifier = true;
    if class_index == -1 {
        let ns_index = pool.multiname_namespace_index(name_index);
        if ns_index == 0 {
            show_modifier = false;
        } else {
            let kind = pool.namespace_kind(ns_index);
            if kind != 22 && kind != 23 {
                show_modifier = false;
            }
        }
    }
    if show_modifier {
        write_modifiers(
            writer,
            abc,
            &pool,
            trait_,
            is_static,
            inside_interface,
            class_index,
            script_index,
        );
    }

    let assigned = convert_data.assigned_value(&TraitKey::of(trait_));
    if class_index == -1
        && let Some(assignment) = assigned
        && assignment.initializer == TRAIT_SCRIPT_INITIALIZER
        && matches!(
            assignment.value.kind,
            crate::ir::ExprKind::FunctionRef { .. }
        )
    {
        write_assigned_value(
            writer,
            abc,
            abc_index,
            assignment,
            swf_version,
            class_index,
            script_index,
            fully_qualified_names,
        );
        return;
    }

    // getNameStr
    let is_namespace_decl =
        is_namespace_value_kind(trait_.value_kind) && trait_.type_or_target == 0;
    let keyword = if is_namespace_decl {
        "namespace"
    } else if trait_.tag() == 6 {
        "const"
    } else {
        "var"
    };
    writer.hilight_special(&format!("{keyword} "), HighlightSpecialType::TraitType);
    let plain_name = pool.multiname_get_name(name_index, &HashSet::new(), &[], false, true);
    writer.hilight_special(&plain_name, HighlightSpecialType::TraitName);
    if !is_namespace_decl {
        let type_str = if trait_.type_or_target == 0 {
            String::from("*")
        } else {
            pool.multiname_get_name(
                i32::try_from(trait_.type_or_target).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            )
        };
        writer.hilight_special(&format!(":{type_str}"), HighlightSpecialType::TraitTypeName);
    }

    // hasValueStr / getValueStr
    let has_namespace_value = trait_.value_kind == 0x08
        && pool.namespace_kind(i32::try_from(trait_.value).unwrap_or(0)) == 23;
    let has_value = assigned.is_some() || (trait_.value_kind != 0 && !has_namespace_value);
    if has_value {
        writer.append(" = ");
        if let Some(assignment) = assigned {
            write_assigned_value(
                writer,
                abc,
                abc_index,
                assignment,
                swf_version,
                class_index,
                script_index,
                fully_qualified_names,
            );
        } else {
            let rendered = value_kind_as_string(&pool, abc, trait_.value, trait_.value_kind);
            writer.hilight_special(&rendered, HighlightSpecialType::TraitValue);
        }
    }
    writer.append(";");
    writer.new_line();
}
