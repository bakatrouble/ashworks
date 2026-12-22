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

use crate::flash::exporters::script::dependency_parser::namespace::ParseDependenciesFromNsArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname as PoolMultiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

pub mod abc_helpers;
pub mod method_info;
pub mod namespace;
pub mod scan;
pub mod scan_types;

pub use method_info::{parse_dependencies_from_method_info, parse_dependencies_from_new_functions};

pub use abc_helpers::abc_ns_value_to_name;

use namespace::parse_dependencies_from_ns;

const KIND_NAMESPACE: i32 = 8;

/// Arguments for [`parse_dependencies_from_multiname`].
pub struct ParseDependenciesFromMultinameArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub dependency_type: DependencyType,
    pub uses: &'a5 mut NamespaceUses,
}

/// Dependencies from a multiname (Java
/// `parseDependenciesFromMultiname` core;
/// `ignored_custom` is unused upstream in
/// this overload and dropped here).
pub fn parse_dependencies_from_multiname(
    args: ParseDependenciesFromMultinameArgs<'_, '_, '_, '_, '_>,
) {
    let ParseDependenciesFromMultinameArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
    } = args;
    parse_from_multiname_inner(ParseFromMultinameInnerArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
        member_access: false,
    });
}

/// Arguments for [`parse_dependencies_from_multiname_member`].
pub struct ParseDependenciesFromMultinameMemberArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub dependency_type: DependencyType,
    pub uses: &'a5 mut NamespaceUses,
    pub member_access: bool,
}

/// Multiname dependencies with member-access
/// namespace handling (Java private overload
/// with `memberAccess = true`).
pub fn parse_dependencies_from_multiname_member(
    args: ParseDependenciesFromMultinameMemberArgs<'_, '_, '_, '_, '_>,
) {
    let ParseDependenciesFromMultinameMemberArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
        member_access,
    } = args;
    parse_from_multiname_inner(ParseFromMultinameInnerArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
        member_access,
    });
}

/// Arguments for [`parse_from_multiname_inner`].
struct ParseFromMultinameInnerArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub multiname_index: i32,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub dependency_type: DependencyType,
    pub uses: &'a5 mut NamespaceUses,
    pub member_access: bool,
}

fn parse_from_multiname_inner(args: ParseFromMultinameInnerArgs<'_, '_, '_, '_, '_>) {
    let ParseFromMultinameInnerArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
        member_access,
    } = args;
    let pool = Avm2ConstantPool::new(abc.clone());
    let Some(multiname) = pool.get_multiname(multiname_index) else {
        return;
    };
    if let PoolMultiname::TypeName { name, params } = multiname {
        let (qname_index, params) = (*name, params.clone());
        if qname_index != 0 {
            parse_from_multiname_inner(ParseFromMultinameInnerArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                multiname_index: i32::try_from(qname_index).unwrap_or(0),
                ignore_package,
                dependency_type,
                uses,
                member_access,
            });
        }
        for param in params {
            if param != 0 {
                parse_from_multiname_inner(ParseFromMultinameInnerArgs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    dependencies,
                    multiname_index: i32::try_from(param).unwrap_or(0),
                    ignore_package,
                    dependency_type,
                    uses,
                    member_access,
                });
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
        parse_dependencies_from_ns(ParseDependenciesFromNsArgs {
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            namespace_index: ns_index,
            ignore_package,
            name: &name,
            namespace_suffix: &namespace_suffix,
            dependency_type,
            uses,
            open_namespace: false,
            member_access,
        });
    }
    let set_index = pool.multiname_namespace_set_index(multiname_index);
    if set_index > 0 {
        let set: Vec<u32> = pool.namespace_set(set_index).to_vec();
        let wildcard = set.len() > 1;
        for entry in set {
            parse_dependencies_from_ns(ParseDependenciesFromNsArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                namespace_index: i32::try_from(entry).unwrap_or(0),
                ignore_package,
                name: if wildcard { "*" } else { &name },
                namespace_suffix: if wildcard { "" } else { &namespace_suffix },
                dependency_type,
                uses,
                open_namespace: wildcard || pool.multiname_needs_name(multiname_index),
                member_access: false,
            });
        }
    }
}
