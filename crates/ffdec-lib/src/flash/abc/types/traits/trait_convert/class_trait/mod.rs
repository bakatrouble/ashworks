// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `TraitClass.toString` +
//! `Traits.toString` dispatch + `InstanceInfo`
//! class header over in-tree records.
//!
//! Documented deviations:
//! - `[SWF(...)]` document-class metadata prints
//!   from `ConvertData.swf_metadata_lines`
//!   (exporter-precomputed, FLEX-229 slice 3c).
//!   `[Embed(...)]` headers are the
//!   synthesized ones from `InstanceInfo`
//!   (see `embed` module), looked up by raw
//!   class name in `ConvertData.embed_lines`
//!   (Java resolves them through
//!   `abc.getSwf()` at print time).
//! - The Java `convert()` pre-pass (which
//!   collects assigned values into a
//!   `NulWriter`) is approximated by
//!   pre-converting the class/instance
//!   initializer bodies here and discarding
//!   their items at that stage.
//! - `frameTraitNames` (frame-script analysis)
//!   is empty.
//! - `makePackages` list generation is
//!   deferred to the script-generation slice.

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Instance, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::{Avm2ConstantPool, namespace_kind_to_prefix};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;
use crate::graph::dotted_chain::DottedChain;

/// Trait category filter (Java `Class[]`
/// traitTypes varargs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraitKindFilter {
    /// Slot/const traits.
    SlotConst,
    /// Method/getter/setter traits.
    MethodGetterSetter,
    /// Function traits.
    Function,
    /// Class traits.
    Class,
}

impl TraitKindFilter {
    fn matches(self, trait_: &Trait) -> bool {
        match self {
            Self::SlotConst => trait_.tag() == 0 || trait_.tag() == 6,
            Self::MethodGetterSetter => (1..=3).contains(&trait_.tag()),
            Self::Function => trait_.tag() == 5,
            Self::Class => trait_.tag() == 4,
        }
    }
}

/// Writes the class header (Java
/// `InstanceInfo.getClassHeaderStr` core;
/// the synthesized `[Embed(...)]` lines from
/// `embed_lines` print first, Java
/// InstanceInfo.java:173-296).
pub fn write_class_header(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &Instance,
    fully_qualified_names: &[DottedChain],
    embed_lines: &[String],
) {
    for line in embed_lines {
        writer.append(line);
        writer.new_line();
    }
    let name_index = i32::try_from(instance.name).unwrap_or(0);
    let ns_index = pool.multiname_namespace_index(name_index);
    let prefix = if ns_index == 0 {
        ""
    } else {
        namespace_kind_to_prefix(pool.namespace_kind(ns_index)).unwrap_or("?")
    };
    // allowPrivate=false (Java TraitClass call).
    let prefix = if prefix == "private" { "" } else { prefix };
    if !prefix.is_empty() {
        writer.append(prefix);
        writer.append(" ");
    }
    if instance.flags & 0x02 != 0 {
        writer.append("final ");
    }
    let is_interface = instance.flags & 0x04 != 0;
    if !is_interface && instance.flags & 0x01 == 0 {
        writer.append("dynamic ");
    }
    writer.append(if is_interface { "interface " } else { "class " });
    let class_name = pool.multiname_get_name(name_index, &HashSet::new(), &[], false, true);
    writer.hilight_special(&class_name, HighlightSpecialType::ClassName);
    // Non-nullable marker (Java InstanceInfo.java:324-326 +
    // isNullable at :396-398): printed only when
    // CLASS_NON_NULLABLE (16, :109) is SET.
    if instance.flags & 16 != 0 {
        writer.append("!");
    }
    if instance.super_name > 0 {
        let super_index = i32::try_from(instance.super_name).unwrap_or(0);
        let parent_name = pool.multiname_get_name(
            super_index,
            &HashSet::new(),
            fully_qualified_names,
            false,
            true,
        );
        if parent_name != "Object" {
            writer.append(" extends ");
            writer.hilight_special(&parent_name, HighlightSpecialType::TypeName);
        }
    }
    if !instance.interfaces.is_empty() {
        writer.append(if is_interface {
            " extends "
        } else {
            " implements "
        });
        for (position, interface_index) in instance.interfaces.iter().enumerate() {
            if position > 0 {
                writer.append(", ");
            }
            let name = pool.multiname_get_name(
                i32::try_from(*interface_index).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            );
            writer.hilight_special(&name, HighlightSpecialType::TypeName);
        }
    }
    let _ = abc;
}

fn plain_name(pool: &Avm2ConstantPool, trait_: &Trait, suffix: bool) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        suffix,
    )
}

/// Trait list printing (Java `Traits.toString`
/// filtered overload, sequential path).
#[expect(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
pub fn traits_to_string(
    writer: &mut GraphTextWriter,
    traits: &[Trait],
    filter: &[TraitKindFilter],
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    first: &mut bool,
    ignored_trait_names: &[String],
    fully_qualified_names: &[DottedChain],
) {
    let pool = Avm2ConstantPool::new(abc.clone());
    for trait_ in traits {
        if !filter.is_empty() && !filter.iter().any(|kind| kind.matches(trait_)) {
            continue;
        }
        if ignored_trait_names.contains(&plain_name(&pool, trait_, false)) {
            continue;
        }
        let is_slot_const = trait_.tag() == 0 || trait_.tag() == 6;
        if is_slot_const && is_static && convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if !*first {
            writer.new_line();
        }
        *first = false;
        match trait_.tag() {
            0 | 6 => super::slot_const_to_string(
                writer,
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                is_static,
                class_index,
                script_index,
                inside_interface,
                fully_qualified_names,
            ),
            1..=3 => super::method_trait_to_string(
                writer,
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                is_static,
                class_index,
                script_index,
                inside_interface,
                fully_qualified_names,
            ),
            5 => super::function_trait_to_string(
                writer,
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                is_static,
                class_index,
                script_index,
                inside_interface,
                fully_qualified_names,
            ),
            4 => class_body::class_trait_to_string(
                writer,
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                script_index,
                fully_qualified_names,
            ),
            _ => {}
        }
    }
}

fn find_body_rc(
    abc: &Rc<Abc>,
    method_index: u32,
) -> Option<(usize, Rc<abc::structured::MethodBody>)> {
    abc.bodies
        .iter()
        .position(|body| body.method == method_index)
        .map(|pos| (pos, Rc::new(abc.bodies[pos].clone())))
}

pub mod class_body;
pub mod constructor;
pub mod embed;
pub mod prefetch;

pub use class_body::class_trait_to_string;
pub use embed::{embed_lines_by_class, swf_metadata_line_by_class};
