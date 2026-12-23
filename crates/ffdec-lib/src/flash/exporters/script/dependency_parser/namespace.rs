// SPDX-License-Identifier: LGPL-3.0-or-later
//! Namespace-side dependency parsing (split
//! for the layout limit; see `super` module
//! doc).

use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname as PoolMultiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

use super::abc_namespaces::{
    builtin_ns_chain, find_class_namespace, find_script_private_namespace,
};
use crate::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
use crate::flash::helpers::utf8_codec::utf8_decode;

const KIND_NAMESPACE: i32 = 8;
const KIND_PACKAGE: i32 = 22;
const KIND_PACKAGE_INTERNAL: i32 = 23;

pub(super) fn abc_pos_of(abc_index: &AbcIndexing, abc: &Rc<Abc>) -> Option<usize> {
    abc_index
        .abcs()
        .iter()
        .position(|candidate| Rc::ptr_eq(candidate, abc))
}

/// Whether the URI names an interface member
/// namespace (Java `isInterfaceNamespace`;
/// `IdentifiersDeobfuscation` tail deferred).
fn is_interface_namespace(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    uri: &str,
    member_access: bool,
) -> bool {
    // AVM2 names interface members with an
    // implicit package:Interface namespace.
    let name = DottedChain::parse_no_suffix(Some(&uri.replace(':', ".")));
    let interface_uri = if name.len() > 1 {
        format!(
            "{}:{}",
            name.get_without_last().to_raw_string(),
            name.get_last()
        )
    } else {
        name.get_last().to_string()
    };
    if uri != interface_uri {
        return false;
    }
    let found = abc_index.find_class(
        &name.to_raw_string(),
        abc_pos_of(abc_index, abc),
        if script_index < 0 {
            None
        } else {
            Some(script_index)
        },
    );
    if let Some(rec) = found {
        if let Some(owner) = abc_index.abc_at(rec.abc_pos)
            && let Some(instance) = owner.instances.get(rec.index)
        {
            return instance.flags & 0x04 != 0;
        }
        return false;
    }
    if has_script_interface_namespace(abc, script_index, uri) {
        return true;
    }
    if !member_access || name.len() < 2 {
        return false;
    }
    let pkg = name.get_without_last().to_raw_string();
    let type_name = name.get_last().to_string();
    if get_qname_id(abc, &type_name, KIND_PACKAGE, &pkg) > 0 {
        return true;
    }
    // A base interface from a linked library
    // can survive only as its member namespace;
    // the `IdentifiersDeobfuscation` validity
    // check is deferred (returns false).
    let _ = (type_name, pkg);
    false
}

fn has_script_interface_namespace(abc: &Rc<Abc>, script_index: i32, uri: &str) -> bool {
    let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
    else {
        return false;
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    for trait_ in &script.traits {
        if trait_.tag() != 4 {
            continue;
        }
        let Some(instance) = abc
            .instances
            .get(usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX))
        else {
            continue;
        };
        if instance.flags & 0x04 == 0 {
            continue;
        }
        for member in &instance.traits {
            let name_idx = i32::try_from(member.name).unwrap_or(0);
            if pool.multiname_simple_namespace_kind(name_idx) == KIND_NAMESPACE {
                let raw = pool
                    .multiname_simple_namespace_name(name_idx)
                    .map_or_else(String::new, |chain| chain.to_raw_string());
                if raw == uri {
                    return true;
                }
            }
        }
    }
    false
}

fn get_qname_id(abc: &Abc, name: &str, kind: i32, pkg: &str) -> i32 {
    let name_id = pool_string_id(abc, name);
    let ns_id = pool_namespace_id(abc, kind, pkg);
    if name_id <= 0 || ns_id <= 0 {
        return 0;
    }
    for (index, multiname) in abc.pool.multinames.iter().enumerate() {
        if let PoolMultiname::QName { ns, name: n } = multiname
            && u32::try_from(ns_id).ok() == Some(*ns)
            && u32::try_from(name_id).ok() == Some(*n)
        {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    0
}

fn pool_string_id(abc: &Abc, value: &str) -> i32 {
    for (index, entry) in abc.pool.strings.iter().enumerate() {
        if utf8_decode(entry) == value {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    0
}

fn pool_namespace_id(abc: &Abc, kind: i32, name: &str) -> i32 {
    let name_id = pool_string_id(abc, name);
    if name_id <= 0 {
        return 0;
    }
    for (index, (entry_kind, entry_name)) in abc.pool.namespaces.iter().enumerate() {
        if i32::from(*entry_kind) == kind && u32::try_from(name_id).ok() == Some(*entry_name) {
            return i32::try_from(index).unwrap_or(i32::MAX);
        }
    }
    0
}

/// Read-only inputs of [`parse_dependencies_from_ns`].
pub(super) struct ParseDependenciesFromNsInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub namespace_index: i32,
    pub ignore_package: Option<&'a DottedChain>,
    pub name: &'a str,
    pub namespace_suffix: &'a str,
}

/// Mutable outputs of [`parse_dependencies_from_ns`].
pub(super) struct ParseDependenciesFromNsOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

/// Dependencies from one namespace (Java
/// `parseDependenciesFromNS`).
pub(super) fn parse_dependencies_from_ns(
    dependency_type: DependencyType,
    open_namespace: bool,
    member_access: bool,
    inputs: &ParseDependenciesFromNsInputs<'_>,
    outputs: &mut ParseDependenciesFromNsOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let namespace_index = inputs.namespace_index;
    let ignore_package = inputs.ignore_package;
    let name = inputs.name;
    let namespace_suffix = inputs.namespace_suffix;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;

    let pool = Avm2ConstantPool::new(abc.clone());
    let kind = pool.namespace_kind(namespace_index);
    if kind == KIND_NAMESPACE || kind == KIND_PACKAGE_INTERNAL {
        let ns_val = pool.namespace_raw_name(namespace_index);
        if let Some(local) = find_script_private_namespace(abc, &ns_val, script_index) {
            uses.add(local.get_last());
            return;
        }
        let ns_import = abc_index.ns_value_to_name(&ns_val);
        if let Some(ns_import) = &ns_import {
            if !ns_import.is_empty() {
                if *ns_import == builtin_ns_chain() {
                    return;
                }
                uses.add(ns_import.get_last());
                let dep_ns = Dependency::new(ns_import.clone(), DependencyType::Namespace);
                let ignored =
                    ignore_package.is_some_and(|ignore| ns_import.get_without_last() == *ignore);
                if !ignored && !dependencies.contains(&dep_ns) {
                    dependencies.push(dep_ns);
                }
            }
            return;
        }
        if uses.collect_undeclared
            && kind == KIND_NAMESPACE
            && !ns_val.is_empty()
            && find_class_namespace(abc, &ns_val, class_index).is_none()
            && !is_interface_namespace(abc_index, abc, script_index, &ns_val, member_access)
        {
            uses.merge_undeclared(&ns_val, open_namespace);
        }
        return;
    }

    if dependency_type == DependencyType::Namespace {
        return;
    }
    if kind != KIND_PACKAGE {
        return;
    }
    let new_import = pool
        .namespace_name(namespace_index)
        .add(false, name, namespace_suffix);
    let dep = Dependency::new(new_import.clone(), dependency_type);
    if !dependencies.contains(&dep) {
        if new_import.get_without_last() == InitVectorAvm2Item::vector_package() {
            return;
        }
        dependencies.push(dep);
    }
}
