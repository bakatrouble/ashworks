// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait remapping of `ABCCleaner` (Java `walkTraits`,
//! ABCCleaner.java:392-435; split of the `cleaner`
//! module for the layout limit).

use ash_abc_core::structured::{Abc, Trait};

use super::super::detector::expand::is_namespace_value_kind;
use super::super::detector::expand::{
    VC_DECIMAL_OR_FLOAT, VC_DOUBLE, VC_FLOAT4, VC_INT, VC_UINT, VC_UTF8,
};
use super::{ItemKind, ReplaceMap, handle_replace};

/// Remaps a typed constant index by value kind (Java
/// `handleReplaceValueKind`, ABCCleaner.java:360-390).
/// Unlike the detector's router, the cleaner checks
/// both float and decimal support before falling
/// through to the unchanged index.
#[must_use]
pub fn handle_replace_value_kind(
    has_float: bool,
    has_decimal: bool,
    value_kind: u8,
    value_index: i32,
    replace: &ReplaceMap,
) -> i32 {
    match value_kind {
        VC_INT => handle_replace(ItemKind::Int, value_index, replace),
        VC_UINT => handle_replace(ItemKind::Uint, value_index, replace),
        VC_DOUBLE => handle_replace(ItemKind::Double, value_index, replace),
        VC_DECIMAL_OR_FLOAT => {
            if has_float {
                handle_replace(ItemKind::Float, value_index, replace)
            } else if has_decimal {
                handle_replace(ItemKind::Decimal, value_index, replace)
            } else {
                value_index
            }
        }
        VC_FLOAT4 => handle_replace(ItemKind::Float4, value_index, replace),
        VC_UTF8 => handle_replace(ItemKind::String, value_index, replace),
        kind if is_namespace_value_kind(kind) => {
            handle_replace(ItemKind::Namespace, value_index, replace)
        }
        _ => value_index,
    }
}

/// Remaps one `u32` pool index in place via the
/// replace map (Java `handleReplace` call sites).
pub fn remap_field(field: &mut u32, kind: ItemKind, replace: &ReplaceMap) {
    let index = i32::try_from(*field).unwrap_or(-1);
    let replaced = handle_replace(kind, index, replace);
    *field = u32::try_from(replaced).unwrap_or(*field);
}

/// Remaps trait indices in place (Java `walkTraits`,
/// ABCCleaner.java:392-435).
pub fn walk_traits(
    abc: &mut Abc,
    traits: &mut [Trait],
    replace: &ReplaceMap,
    has_float: bool,
    has_decimal: bool,
) {
    for trait_ in traits.iter_mut() {
        if trait_.has_metadata()
            && let Some(metadata) = &mut trait_.metadata
        {
            for md in metadata.iter_mut() {
                remap_field(md, ItemKind::MetadataInfo, replace);
            }
        }
        remap_field(&mut trait_.name, ItemKind::Multiname, replace);
        match trait_.tag() {
            1..=3 | 5 => {
                remap_field(&mut trait_.type_or_target, ItemKind::MethodInfo, replace);
            }
            0 | 6 => {
                remap_field(&mut trait_.type_or_target, ItemKind::Multiname, replace);
                let replaced = handle_replace_value_kind(
                    has_float,
                    has_decimal,
                    trait_.value_kind,
                    i32::try_from(trait_.value).unwrap_or(-1),
                    replace,
                );
                if let Ok(value) = u32::try_from(replaced) {
                    trait_.value = value;
                }
            }
            4 => {
                let class_index = trait_.type_or_target;
                let class_pos = usize::try_from(class_index).unwrap_or(usize::MAX);
                if abc.instances.get(class_pos).is_some() {
                    {
                        let instance = &mut abc.instances[class_pos];
                        // Java checks (flags & CLASS_PROTECTEDNS)
                        // (ABCCleaner.java:417-419); the
                        // has_protected_ns field mirrors it.
                        if instance.has_protected_ns {
                            remap_field(&mut instance.protected_ns, ItemKind::Namespace, replace);
                        }
                        remap_field(&mut instance.name, ItemKind::Multiname, replace);
                        remap_field(&mut instance.super_name, ItemKind::Multiname, replace);
                        for iface in &mut instance.interfaces {
                            remap_field(iface, ItemKind::Multiname, replace);
                        }
                        remap_field(&mut instance.init_method, ItemKind::MethodInfo, replace);
                    }
                    let mut instance_traits = std::mem::take(&mut abc.instances[class_pos].traits);
                    walk_traits(abc, &mut instance_traits, replace, has_float, has_decimal);
                    abc.instances[class_pos].traits = instance_traits;
                    if abc.classes.get(class_pos).is_some() {
                        remap_field(
                            &mut abc.classes[class_pos].init_method,
                            ItemKind::MethodInfo,
                            replace,
                        );
                        let mut class_traits = std::mem::take(&mut abc.classes[class_pos].traits);
                        walk_traits(abc, &mut class_traits, replace, has_float, has_decimal);
                        abc.classes[class_pos].traits = class_traits;
                    }
                    remap_field(&mut trait_.type_or_target, ItemKind::Class, replace);
                }
            }
            _ => {}
        }
    }
}
