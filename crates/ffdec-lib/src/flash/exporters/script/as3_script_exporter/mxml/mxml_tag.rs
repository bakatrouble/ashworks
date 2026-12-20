// SPDX-License-Identifier: LGPL-3.0-or-later
//! MXML tag-name and method-trait matching helpers
//! (split of `mod.rs` for the layout limit).

use std::collections::HashSet;

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPack;

use super::{Namespaces, ns_key_for_value, ns_put, ns_value_for_key};

/// Method traits by resolved name (IR form of
/// `matching_method_traits` index matching).
pub(super) fn matching_method_traits_by_name<'a>(
    pack: &'a ScriptPack,
    class_index: i32,
    name: &str,
) -> Vec<&'a Trait> {
    let mut ret = Vec::new();
    let Some(instance) = pack
        .abc
        .instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
    else {
        return ret;
    };
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    for trait_ in &instance.traits {
        if (1..=3).contains(&trait_.tag())
            && pool.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &HashSet::new(),
                &[],
                true,
                true,
            ) == name
        {
            ret.push(trait_);
        }
    }
    ret
}

/// Tag name from a parent name + package base (shared
/// namespace-prefix logic of `get_tag_name`).
pub(super) fn tag_name_with_ns(
    parent_name: &str,
    pkg_base: &str,
    namespaces: &mut Namespaces,
) -> String {
    let mut pkg = pkg_base.to_string();
    pkg.push_str(".*");
    let ns: String = if pkg.starts_with("spark.") {
        ns_put(namespaces, "s", "library://ns.adobe.com/flex/spark");
        "s".to_string()
    } else if pkg.starts_with("mx.") {
        ns_put(namespaces, "mx", "library://ns.adobe.com/flex/mx");
        "mx".to_string()
    } else if let Some(existing) = ns_key_for_value(namespaces, &pkg) {
        existing.to_string()
    } else {
        let mut candidate = "pkg".to_string();
        let mut i = 1_i32;
        while ns_value_for_key(namespaces, &candidate).is_some() {
            i += 1;
            candidate = format!("pkg{i}");
        }
        ns_put(namespaces, &candidate, &pkg);
        candidate
    };
    format!("{ns}:{parent_name}")
}

/// Tag name by parent name under a class multiname's
/// namespace (IR form of the `get_tag_name` name axis).
pub(super) fn get_tag_name_named(
    pack: &ScriptPack,
    class_multiname: i32,
    parent_name: &str,
    namespaces: &mut Namespaces,
) -> String {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    let pkg_base = pool
        .multiname_simple_namespace_name(class_multiname)
        .map_or_else(String::new, |chain| chain.to_raw_string());
    tag_name_with_ns(parent_name, &pkg_base, namespaces)
}

/// Tag name for a member callee expression (IR form of
/// `get_tag_name(pack, construct_name, construct_name)`):
/// parent from the resolved name, package from the
/// retained display prefix.
pub(super) fn get_tag_name_for_member(
    callee: &crate::ir::ExprRef,
    namespaces: &mut Namespaces,
) -> String {
    let (parent_name, pkg_base) = match &callee.kind {
        crate::ir::ExprKind::Member {
            display, eval_name, ..
        } => {
            let parent = eval_name.as_ref().map_or_else(
                || display.rsplit("::").next().unwrap_or(display).to_string(),
                ToString::to_string,
            );
            let pkg = if display.contains("::") {
                display.split("::").next().unwrap_or("").to_string()
            } else {
                String::new()
            };
            (parent, pkg)
        }
        _ => (String::new(), String::new()),
    };
    tag_name_with_ns(&parent_name, &pkg_base, namespaces)
}
