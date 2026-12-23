// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `DependencyParser.java`
//! multiname/namespace parsing plus the ABC
//! namespace helpers it calls
//! (`ABC.findScriptPrivateNamespace`/
//! `findClassNamespace`/`nsValueToName`).
//!
//! Documented deviations:
//! - Method-info parsing lives in
//!   `method_info` (raw instruction scan; see
//!   its module doc).
//! - The final `IdentifiersDeobfuscation`
//!   branch of `isInterfaceNamespace` returns
//!   false (deobfuscation not ported).
//! - Multinames are pool indices here (Java
//!   `Multiname` objects resolve through the
//!   `Avm2ConstantPool` adapter).

use crate::flash::exporters::script::dependency_parser::namespace::{
    ParseDependenciesFromNsInputs, ParseDependenciesFromNsOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname as PoolMultiname;
use ash_abc_core::structured::Abc;

use crate::dotted_chain::DottedChain;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;

/// ABC namespace helpers (defined in
/// `graph::abc_namespaces` beside the ABC indexing data);
/// re-exported here for the existing path.
pub use crate::graph::abc_namespaces;
pub mod method_info;
pub mod namespace;
pub mod scan;
pub mod scan_types;

pub use method_info::{parse_dependencies_from_method_info, parse_dependencies_from_new_functions};

pub use abc_namespaces::abc_ns_value_to_name;

use namespace::parse_dependencies_from_ns;

const KIND_NAMESPACE: i32 = 8;

/// Read-only inputs of [`parse_dependencies_from_multiname`].
pub struct ParseDependenciesFromMultinameInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a DottedChain>,
    pub dependency_type: DependencyType,
}

/// Mutable outputs of [`parse_dependencies_from_multiname`].
pub struct ParseDependenciesFromMultinameOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

/// Dependencies from a multiname (Java
/// `parseDependenciesFromMultiname` core;
/// `ignored_custom` is unused upstream in
/// this overload and dropped here).
pub fn parse_dependencies_from_multiname(
    inputs: &ParseDependenciesFromMultinameInputs<'_>,
    outputs: &mut ParseDependenciesFromMultinameOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let multiname_index = inputs.multiname_index;
    let ignore_package = inputs.ignore_package;
    let dependency_type = inputs.dependency_type;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;

    parse_from_multiname(
        &ParseFromMultinameInnerInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            multiname_index,
            ignore_package,
            dependency_type,
            member_access: false,
        },
        &mut ParseFromMultinameInnerOutputs { dependencies, uses },
    );
}

/// Read-only inputs of [`parse_dependencies_from_multiname_member`].
pub struct ParseDependenciesFromMultinameMemberInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a DottedChain>,
    pub dependency_type: DependencyType,
    pub member_access: bool,
}

/// Mutable outputs of [`parse_dependencies_from_multiname_member`].
pub struct ParseDependenciesFromMultinameMemberOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

/// Multiname dependencies with member-access
/// namespace handling (Java private overload
/// with `memberAccess = true`).
pub fn parse_dependencies_from_multiname_member(
    inputs: &ParseDependenciesFromMultinameMemberInputs<'_>,
    outputs: &mut ParseDependenciesFromMultinameMemberOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let multiname_index = inputs.multiname_index;
    let ignore_package = inputs.ignore_package;
    let dependency_type = inputs.dependency_type;
    let member_access = inputs.member_access;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;

    parse_from_multiname(
        &ParseFromMultinameInnerInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            multiname_index,
            ignore_package,
            dependency_type,
            member_access,
        },
        &mut ParseFromMultinameInnerOutputs { dependencies, uses },
    );
}

/// Read-only inputs of [`parse_from_multiname_inner`].
struct ParseFromMultinameInnerInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a DottedChain>,
    pub dependency_type: DependencyType,
    pub member_access: bool,
}

/// Mutable outputs of [`parse_from_multiname_inner`].
struct ParseFromMultinameInnerOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

fn parse_from_multiname(
    inputs: &ParseFromMultinameInnerInputs<'_>,
    outputs: &mut ParseFromMultinameInnerOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let dependencies = &mut *outputs.dependencies;
    let multiname_index = inputs.multiname_index;
    let ignore_package = inputs.ignore_package;
    let dependency_type = inputs.dependency_type;
    let uses = &mut *outputs.uses;
    let member_access = inputs.member_access;
    let pool = Avm2ConstantPool::new(abc.clone());
    let Some(multiname) = pool.get_multiname(multiname_index) else {
        return;
    };
    if let PoolMultiname::TypeName { name, params } = multiname {
        let (qname_index, params) = (*name, params.clone());
        if qname_index != 0 {
            parse_from_multiname(
                &ParseFromMultinameInnerInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    multiname_index: i32::try_from(qname_index).unwrap_or(0),
                    ignore_package,
                    dependency_type,
                    member_access,
                },
                &mut ParseFromMultinameInnerOutputs { dependencies, uses },
            );
        }
        for param in params {
            if param != 0 {
                parse_from_multiname(
                    &ParseFromMultinameInnerInputs {
                        abc_index,
                        abc,
                        script_index,
                        class_index,
                        multiname_index: i32::try_from(param).unwrap_or(0),
                        ignore_package,
                        dependency_type,
                        member_access,
                    },
                    &mut ParseFromMultinameInnerOutputs { dependencies, uses },
                );
            }
        }
        return;
    }
    let ns_index = pool.multiname_namespace_index(multiname_index);
    let mut name = pool.multiname_get_name(multiname_index, &HashSet::new(), &[], true, false);
    let mut namespace_suffix = pool.multiname_namespace_suffix(multiname_index);
    if name.is_empty() {
        name = "*".to_string();
        namespace_suffix = String::new();
    }
    if !pool.multiname_does_display_namespace(multiname_index)
        || (uses.collect_undeclared && pool.namespace_kind(ns_index) == KIND_NAMESPACE)
    {
        // Index 0 (any-namespace / no namespace)
        // parses as a no-op in `parse_dependencies_from_ns`.
        parse_dependencies_from_ns(
            dependency_type,
            false,
            member_access,
            &ParseDependenciesFromNsInputs {
                abc_index,
                abc,
                script_index,
                class_index,
                namespace_index: ns_index,
                ignore_package,
                name: &name,
                namespace_suffix: &namespace_suffix,
            },
            &mut ParseDependenciesFromNsOutputs { dependencies, uses },
        );
    }
    let set_index = pool.multiname_namespace_set_index(multiname_index);
    if set_index > 0 {
        let set: Vec<u32> = pool.namespace_set(set_index).to_vec();
        let wildcard = set.len() > 1;
        for entry in set {
            parse_dependencies_from_ns(
                dependency_type,
                wildcard || pool.multiname_needs_name(multiname_index),
                false,
                &ParseDependenciesFromNsInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    namespace_index: i32::try_from(entry).unwrap_or(0),
                    ignore_package,
                    name: if wildcard { "*" } else { &name },
                    namespace_suffix: if wildcard { "" } else { &namespace_suffix },
                },
                &mut ParseDependenciesFromNsOutputs { dependencies, uses },
            );
        }
    }
}
