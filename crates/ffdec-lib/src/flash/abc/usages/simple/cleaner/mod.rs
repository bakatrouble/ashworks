// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ABCCleaner.java`
//! (flash/abc/usages/simple/ABCCleaner.java:53-436)
//! onto in-tree `ash_abc_core::structured::Abc` records.
//! Trait remapping lives in `traits_walk`, the pool
//! rebuild in `pool` (layout-gate splits).
//!
//! Documented deviations:
//! - `clearAllCaches` / `saveToStream` data-size
//!   recalculation / `parentTag.setModified` /
//!   `fireChanged` (ABCCleaner.java:341-350) have no
//!   in-tree equivalents and are skipped.
//! - Body code operands are remapped over the decoded
//!   instruction list and re-encoded with
//!   `Avm2Code::get_bytes` (Java mutates the decoded
//!   `AVM2Code` in place; `setModified` has no port
//!   equivalent).
//! - Float/float4 pool sections do not exist in-tree
//!   (see `pool`); the float4 loop is dead upstream
//!   (`hasFloat4Support` is always false,
//!   ABC.java:929-931).

pub mod pool;
pub mod traits_walk;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    DAT_CLASS_INDEX, DAT_DECIMAL_INDEX, DAT_DOUBLE_INDEX, DAT_FLOAT_INDEX, DAT_FLOAT4_INDEX,
    DAT_INT_INDEX, DAT_METHOD_INDEX, DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_STRING_INDEX,
    DAT_UINT_INDEX,
};

use super::detector::{
    AbcSimpleUsageDetector, FLAG_HAS_OPTIONAL, FLAG_HAS_PARAMNAMES, ItemKind, UsagesMap,
    has_decimal_support, has_float_support,
};
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;
use pool::rebuild_pool;
use traits_walk::{handle_replace_value_kind, remap_field, walk_traits};

/// Old-index to new-index replacements per kind
/// (Java `replaceMap`, ABCCleaner.java:71).
pub type ReplaceMap = HashMap<ItemKind, FastHashMap<i32, i32>>;

/// Unreferenced indices per kind (Java
/// `notReferencedIndices`, ABCCleaner.java:70).
pub type NotReferencedMap = HashMap<ItemKind, HashSet<i32>>;

/// Removes unused constant-pool and structural items
/// (Java `ABCCleaner`).
pub struct AbcCleaner;

impl AbcCleaner {
    /// Cleans unused items from an ABC (Java `clean`,
    /// ABCCleaner.java:66-351).
    pub fn clean(abc: &mut Abc) {
        let has_float = has_float_support(abc);
        let has_decimal = has_decimal_support(abc);
        let mut detector = AbcSimpleUsageDetector::new(Rc::new(abc.clone()));
        detector.detect();
        let usages = detector.usages();

        let (not_referenced, replace) = build_replace_maps(usages);

        for script_pos in 0..abc.scripts.len() {
            remap_field(
                &mut abc.scripts[script_pos].init_method,
                ItemKind::MethodInfo,
                &replace,
            );
            let mut traits = std::mem::take(&mut abc.scripts[script_pos].traits);
            walk_traits(abc, &mut traits, &replace, has_float, has_decimal);
            abc.scripts[script_pos].traits = traits;
        }

        remap_methods_and_metadata(abc, &not_referenced, &replace, has_float, has_decimal);

        remap_pool(abc, &not_referenced, &replace);

        clean_bodies(abc, &not_referenced, &replace, has_float, has_decimal);
        rebuild_pool(abc, &not_referenced);

        remove_unreferenced(&mut abc.metadata, &not_referenced, ItemKind::MetadataInfo);
        remove_unreferenced(&mut abc.bodies, &not_referenced, ItemKind::MethodBody);
        remove_unreferenced(&mut abc.methods, &not_referenced, ItemKind::MethodInfo);
        // Instances and classes are removed together
        // (Java ABCCleaner.java:335-340).
        for class_pos in (0..abc.instances.len()).rev() {
            if is_not_referenced(&not_referenced, ItemKind::Class, class_pos) {
                abc.instances.remove(class_pos);
                if class_pos < abc.classes.len() {
                    abc.classes.remove(class_pos);
                }
            }
        }
    }
}

/// Replace/unreferenced maps of [`clean`].
fn build_replace_maps(usages: &UsagesMap) -> (NotReferencedMap, ReplaceMap) {
    let mut not_referenced: NotReferencedMap = HashMap::new();
    let mut replace: ReplaceMap = HashMap::new();
    for (kind, lists) in usages {
        let mut replaced: FastHashMap<i32, i32> = fast_hash_map();
        let mut unreferenced: HashSet<i32> = HashSet::new();
        let start = usize::from(kind.has_reserved_zero_index());
        if kind.has_reserved_zero_index() {
            replaced.insert(0, 0);
        }
        let mut pos = i32::try_from(start).unwrap_or(0);
        for (offset, list) in lists.iter().enumerate().skip(start) {
            let i = i32::try_from(offset).unwrap_or(i32::MAX);
            if list.is_empty() {
                unreferenced.insert(i);
            } else {
                replaced.insert(i, pos);
                pos += 1;
            }
        }
        not_referenced.insert(*kind, unreferenced);
        replace.insert(*kind, replaced);
    }
    (not_referenced, replace)
}

/// Method/metadata remap phase of [`clean`].
fn remap_methods_and_metadata(
    abc: &mut Abc,
    not_referenced: &NotReferencedMap,
    replace: &ReplaceMap,
    has_float: bool,
    has_decimal: bool,
) {
    for method_pos in 0..abc.methods.len() {
        if is_not_referenced(not_referenced, ItemKind::MethodInfo, method_pos) {
            continue;
        }
        let method = &mut abc.methods[method_pos];
        remap_field(&mut method.name, ItemKind::String, replace);
        if method.flags & FLAG_HAS_PARAMNAMES != 0 {
            for param_name in &mut method.param_names {
                remap_field(param_name, ItemKind::String, replace);
            }
        }
        if method.flags & FLAG_HAS_OPTIONAL != 0 {
            for (value_index, value_kind) in &mut method.optional {
                let replaced = handle_replace_value_kind(
                    has_float,
                    has_decimal,
                    *value_kind,
                    i32::try_from(*value_index).unwrap_or(-1),
                    replace,
                );
                if let Ok(v) = u32::try_from(replaced) {
                    *value_index = v;
                }
            }
        }
        for param_type in &mut method.params {
            remap_field(param_type, ItemKind::Multiname, replace);
        }
        remap_field(&mut method.return_type, ItemKind::Multiname, replace);
    }

    for metadata_pos in 0..abc.metadata.len() {
        if is_not_referenced(not_referenced, ItemKind::MetadataInfo, metadata_pos) {
            continue;
        }
        let metadata = &mut abc.metadata[metadata_pos];
        remap_field(&mut metadata.name, ItemKind::String, replace);
        for key in &mut metadata.keys {
            remap_field(key, ItemKind::String, replace);
        }
        for value in &mut metadata.values {
            remap_field(value, ItemKind::String, replace);
        }
    }
}

/// Pool remap phase of [`clean`].
fn remap_pool(abc: &mut Abc, not_referenced: &NotReferencedMap, replace: &ReplaceMap) {
    for mn_pos in 1..abc.pool.multinames.len() {
        if is_not_referenced(not_referenced, ItemKind::Multiname, mn_pos) {
            continue;
        }
        match &mut abc.pool.multinames[mn_pos] {
            Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
                remap_field(name, ItemKind::String, replace);
                remap_field(ns, ItemKind::Namespace, replace);
            }
            Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
                remap_field(name, ItemKind::String, replace);
            }
            Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
                remap_field(name, ItemKind::String, replace);
                remap_field(ns_set, ItemKind::NamespaceSet, replace);
            }
            Multiname::MultinameL { ns_set } | Multiname::MultinameLA { ns_set } => {
                remap_field(ns_set, ItemKind::NamespaceSet, replace);
            }
            Multiname::TypeName { name, params } => {
                remap_field(name, ItemKind::Multiname, replace);
                for param in params.iter_mut() {
                    remap_field(param, ItemKind::Multiname, replace);
                }
            }
            Multiname::RTQNameL | Multiname::RTQNameLA => {}
        }
    }

    for ns_pos in 1..abc.pool.namespaces.len() {
        if is_not_referenced(not_referenced, ItemKind::Namespace, ns_pos) {
            continue;
        }
        let name = &mut abc.pool.namespaces[ns_pos].1;
        remap_field(name, ItemKind::String, replace);
    }

    for set_pos in 1..abc.pool.ns_sets.len() {
        if is_not_referenced(not_referenced, ItemKind::NamespaceSet, set_pos) {
            continue;
        }
        for member in &mut abc.pool.ns_sets[set_pos] {
            remap_field(member, ItemKind::Namespace, replace);
        }
    }
}

/// Whether `pos` is unreferenced for `kind` (Java
/// `notReferencedIndices.get(kind).contains(i)`;
/// kinds absent from the detector map — float4 —
/// reference nothing).
fn is_not_referenced(not_referenced: &NotReferencedMap, kind: ItemKind, pos: usize) -> bool {
    not_referenced
        .get(&kind)
        .is_some_and(|set| set.contains(&i32::try_from(pos).unwrap_or(i32::MAX)))
}

/// Java `handleReplace` (ABCCleaner.java:353-358):
/// the mapped index, or the index unchanged when the
/// kind or index is unmapped.
#[must_use]
pub fn handle_replace(kind: ItemKind, index: i32, replace: &ReplaceMap) -> i32 {
    replace
        .get(&kind)
        .and_then(|map| map.get(&index))
        .copied()
        .unwrap_or(index)
}

/// Removes unreferenced entries back-to-front (Java
/// removal loops, ABCCleaner.java:318-333).
fn remove_unreferenced<T>(list: &mut Vec<T>, not_referenced: &NotReferencedMap, kind: ItemKind) {
    for pos in (0..list.len()).rev() {
        if is_not_referenced(not_referenced, kind, pos) {
            list.remove(pos);
        }
    }
}

/// Body exception/method/trait/code remapping (Java
/// body loop, ABCCleaner.java:175-241).
fn clean_bodies(
    abc: &mut Abc,
    not_referenced: &NotReferencedMap,
    replace: &ReplaceMap,
    has_float: bool,
    has_decimal: bool,
) {
    for body_pos in 0..abc.bodies.len() {
        if is_not_referenced(not_referenced, ItemKind::MethodBody, body_pos) {
            continue;
        }
        {
            let body = &mut abc.bodies[body_pos];
            for exception in &mut body.exceptions {
                remap_field(&mut exception.variable_name, ItemKind::Multiname, replace);
                remap_field(&mut exception.type_name, ItemKind::Multiname, replace);
            }
            remap_field(&mut body.method, ItemKind::MethodInfo, replace);
        }
        let mut traits = std::mem::take(&mut abc.bodies[body_pos].traits);
        walk_traits(abc, &mut traits, replace, has_float, has_decimal);
        abc.bodies[body_pos].traits = traits;
        let bytes = abc.bodies[body_pos].code.clone();
        let mut acode = {
            let body_ref = &abc.bodies[body_pos];
            Avm2Code::from_code_bytes(&bytes, Some(body_ref))
        };
        let mut body_modified = false;
        for ip in 0..acode.code.len() {
            let operand_count = acode.code[ip].definition.operands.len();
            for operand_pos in 0..operand_count {
                let operand_kind = acode.code[ip].definition.operands[operand_pos];
                let Some(old_operand) = acode.code[ip].operands.get(operand_pos).copied() else {
                    continue;
                };
                let kind = match operand_kind {
                    DAT_CLASS_INDEX => Some(ItemKind::Class),
                    DAT_DECIMAL_INDEX => Some(ItemKind::Decimal),
                    DAT_DOUBLE_INDEX => Some(ItemKind::Double),
                    DAT_FLOAT_INDEX => Some(ItemKind::Float),
                    DAT_FLOAT4_INDEX => Some(ItemKind::Float4),
                    DAT_INT_INDEX => Some(ItemKind::Int),
                    DAT_METHOD_INDEX => Some(ItemKind::MethodInfo),
                    DAT_MULTINAME_INDEX => Some(ItemKind::Multiname),
                    DAT_NAMESPACE_INDEX => Some(ItemKind::Namespace),
                    DAT_STRING_INDEX => Some(ItemKind::String),
                    DAT_UINT_INDEX => Some(ItemKind::Uint),
                    _ => None,
                };
                let new_operand = kind.map_or(old_operand, |kind| {
                    handle_replace(kind, old_operand, replace)
                });
                if old_operand != new_operand {
                    acode.code[ip].operands[operand_pos] = new_operand;
                    body_modified = true;
                    let byte_delta = Avm2Instruction::u30_byte_length(new_operand)
                        - Avm2Instruction::u30_byte_length(old_operand);
                    if byte_delta != 0 {
                        acode.update_instruction_byte_count(
                            i32::try_from(ip).unwrap_or(i32::MAX),
                            byte_delta,
                            Some(&mut abc.bodies[body_pos]),
                        );
                    }
                }
            }
        }
        if body_modified {
            abc.bodies[body_pos].code = acode.get_bytes();
        }
    }
}
