// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-ABC rename pass (Java
//! `ABC.deobfuscateIdentifiers` with
//! `doClasses=true`, `flash/abc/ABC.java:787-876`):
//! usage collection (`getStringUsages` :503-530,
//! `getStringUsageTypes` :539-620,
//! `getNsStringUsages` :468-474), classes, then
//! multinames, package namespaces, and
//! `getDefinitionByName` reflection fixups
//! (:831-875).

use std::collections::{HashMap, HashSet};

use abc::constant_pool::Multiname;
use abc::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE;
use crate::flash::abc::avm2::instructions::avm2_instructions::{CallProperty, PushString};

use super::pool_rename::{
    mn_name_index, mn_ns_index, pool_string, rename_pool_name, rename_pool_package,
    set_mn_name_index, string_id_or_add,
};
use super::rename_usages::{collect_string_usages, collect_usage_types};
use super::swf_rename::Renamer;

/// Namespace name indexes (Java
/// `getNsStringUsages`, `ABC.java:468-474`).
fn collect_namespace_usages(abc: &Abc) -> HashSet<u32> {
    abc.pool
        .namespaces
        .iter()
        .skip(1)
        .map(|&(_kind, name)| name)
        .filter(|&name| name != 0)
        .collect()
}

/// Namespace texts of a multiname.
fn multiname_namespaces(abc: &Abc, mn_index: u32) -> Vec<String> {
    let Some(mn) = abc
        .pool
        .multinames
        .get(usize::try_from(mn_index).unwrap_or(usize::MAX))
    else {
        return Vec::new();
    };
    let ns_text = |ns: u32| {
        abc.pool
            .namespaces
            .get(usize::try_from(ns).unwrap_or(usize::MAX))
            .map_or_else(String::new, |&(_k, name)| pool_string(abc, name))
    };
    match mn {
        Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. } => vec![ns_text(*ns)],
        Multiname::Multiname { ns_set, .. } | Multiname::MultinameA { ns_set, .. } => abc
            .pool
            .ns_sets
            .get(usize::try_from(*ns_set).unwrap_or(usize::MAX))
            .map_or_else(Vec::new, |set| set.iter().map(|&ns| ns_text(ns)).collect()),
        _ => Vec::new(),
    }
}

/// One ABC pass (Java `doClasses=true` branch +
/// multiname/namespace loops +
/// `getDefinitionByName` fixups, :791-875).
pub(super) fn rename_abc(renamer: &mut Renamer, abc: &mut Abc) {
    let mut usage_types = collect_usage_types(abc);
    let string_usages = collect_string_usages(abc);
    let namespace_usages = collect_namespace_usages(abc);
    // Classes (name/super/interfaces, each with
    // its namespace renamed as a package).
    for instance_index in 0..abc.instances.len() {
        let (name_mn, super_mn, interfaces) = {
            let instance = &abc.instances[instance_index];
            (
                instance.name,
                instance.super_name,
                instance.interfaces.clone(),
            )
        };
        for (mn, upper) in [(name_mn, true), (super_mn, true)] {
            rename_class_multiname(
                renamer,
                abc,
                mn,
                upper,
                &mut usage_types,
                &string_usages,
                &namespace_usages,
            );
        }
        for iface in interfaces {
            rename_class_multiname(
                renamer,
                abc,
                iface,
                true,
                &mut usage_types,
                &string_usages,
                &namespace_usages,
            );
        }
    }
    // Multinames (Java wildcard skip, :818-820).
    for mn_index in 1..abc.pool.multinames.len() {
        let (name_idx, wildcard) = {
            let mn = &abc.pool.multinames[mn_index];
            (
                mn_name_index(mn),
                matches!(mn, Multiname::Multiname { .. })
                    && pool_string(abc, mn_name_index(mn)) == "*",
            )
        };
        if wildcard {
            continue;
        }
        let new_name = rename_pool_name(
            renamer,
            abc,
            name_idx,
            false,
            &mut usage_types,
            &string_usages,
            &namespace_usages,
        );
        if let Some(mn) = abc.pool.multinames.get_mut(mn_index) {
            set_mn_name_index(mn, new_name);
        }
    }
    // Package namespaces (:823-829).
    for ns_index in 1..abc.pool.namespaces.len() {
        let (kind, name_idx) = abc.pool.namespaces[ns_index];
        if i32::from(kind) != KIND_PACKAGE {
            continue;
        }
        let new_str_index = rename_pool_package(renamer, abc, name_idx, &string_usages);
        abc.pool.namespaces[ns_index].1 = new_str_index;
    }
    fix_definition_by_name(
        renamer,
        abc,
        &mut usage_types,
        &string_usages,
        &namespace_usages,
    );
}

/// Renames one class-side multiname + its package.
#[allow(clippy::too_many_arguments, reason = "mirrors the Java lists")]
fn rename_class_multiname(
    renamer: &mut Renamer,
    abc: &mut Abc,
    mn: u32,
    upper: bool,
    usage_types: &mut HashMap<u32, String>,
    string_usages: &HashSet<u32>,
    namespace_usages: &HashSet<u32>,
) {
    if mn == 0 {
        return;
    }
    let (name_idx, ns_idx) = abc
        .pool
        .multinames
        .get(usize::try_from(mn).unwrap_or(usize::MAX))
        .map_or((0, 0), |m| (mn_name_index(m), mn_ns_index(m)));
    let new_name = rename_pool_name(
        renamer,
        abc,
        name_idx,
        upper,
        usage_types,
        string_usages,
        namespace_usages,
    );
    if let Some(m) = abc
        .pool
        .multinames
        .get_mut(usize::try_from(mn).unwrap_or(usize::MAX))
    {
        set_mn_name_index(m, new_name);
    }
    if ns_idx != 0 {
        let pkg_name_idx = abc
            .pool
            .namespaces
            .get(usize::try_from(ns_idx).unwrap_or(usize::MAX))
            .map_or(0, |&(_k, name)| name);
        let new_str_index = rename_pool_package(renamer, abc, pkg_name_idx, string_usages);
        if let Some(ns) = abc
            .pool
            .namespaces
            .get_mut(usize::try_from(ns_idx).unwrap_or(usize::MAX))
        {
            ns.1 = new_str_index;
        }
    }
}

/// `getDefinitionByName` fixups (Java :831-875):
/// the `pushstring` argument gets its parts
/// renamed through the same map; only affected
/// bodies are re-encoded.
#[allow(clippy::too_many_arguments, reason = "mirrors the Java lists")]
fn fix_definition_by_name(
    renamer: &mut Renamer,
    abc: &mut Abc,
    usage_types: &mut HashMap<u32, String>,
    string_usages: &HashSet<u32>,
    namespace_usages: &HashSet<u32>,
) {
    for body_index in 0..abc.bodies.len() {
        let code_bytes = abc.bodies[body_index].code.clone();
        let mut decoded = Avm2Code::from_code_bytes(&code_bytes, Some(&abc.bodies[body_index]));
        // Snapshot target checks before pool edits.
        let targets: Vec<bool> = decoded
            .code
            .iter()
            .map(|ins| {
                if ins.definition.code != CallProperty {
                    return false;
                }
                let mn = u32::try_from(ins.operands.first().copied().unwrap_or(0)).unwrap_or(0);
                let name = abc
                    .pool
                    .multinames
                    .get(usize::try_from(mn).unwrap_or(usize::MAX))
                    .map_or_else(String::new, |m| pool_string(abc, mn_name_index(m)));
                name == "getDefinitionByName"
                    && multiname_namespaces(abc, mn)
                        .iter()
                        .any(|ns| ns == "flash.utils")
            })
            .collect();
        let mut changed = false;
        for ip in 1..decoded.code.len() {
            if !targets[ip] || decoded.code[ip - 1].definition.code != PushString {
                continue;
            }
            let Some(&str_index) = decoded.code[ip - 1].operands.first() else {
                continue;
            };
            let fullname = pool_string(abc, u32::try_from(str_index).unwrap_or(0));
            let (pkg, class, separator) = if let Some(pos) = fullname.rfind("::") {
                (&fullname[..pos], &fullname[pos + 2..], "::")
            } else if let Some(pos) = fullname.rfind('.') {
                (&fullname[..pos], &fullname[pos + 1..], ".")
            } else {
                ("", fullname.as_str(), "")
            };
            let new_pkg = if pkg.is_empty() {
                String::new()
            } else {
                let pkg_index = string_id_or_add(abc, pkg);
                let new_str_index = rename_pool_package(renamer, abc, pkg_index, string_usages);
                pool_string(abc, new_str_index)
            };
            let name_index = string_id_or_add(abc, class);
            let new_name_index = rename_pool_name(
                renamer,
                abc,
                name_index,
                true,
                usage_types,
                string_usages,
                namespace_usages,
            );
            let new_class = pool_string(abc, new_name_index);
            let full_changed = if new_pkg.is_empty() {
                new_class
            } else {
                format!("{new_pkg}{separator}{new_class}")
            };
            let new_str_index = string_id_or_add(abc, &full_changed);
            if let Some(slot) = decoded.code[ip - 1].operands.first_mut() {
                *slot = i32::try_from(new_str_index).unwrap_or(i32::MAX);
                changed = true;
            }
        }
        if changed {
            abc.bodies[body_index].code = decoded.get_bytes();
        }
    }
}
