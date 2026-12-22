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

/// Dependencies from a multiname (Java
/// `parseDependenciesFromMultiname` core;
/// `ignored_custom` is unused upstream in
/// this overload and dropped here).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn parse_dependencies_from_multiname(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    dependencies: &mut Vec<Dependency>,
    multiname_index: i32,
    ignore_package: Option<&DottedChain>,
    dependency_type: DependencyType,
    uses: &mut NamespaceUses,
) {
    parse_from_multiname_inner(
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index,
        ignore_package,
        dependency_type,
        uses,
        false,
    );
}

/// Multiname dependencies with member-access
/// namespace handling (Java private overload
/// with `memberAccess = true`).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn parse_dependencies_from_multiname_member(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    dependencies: &mut Vec<Dependency>,
    multiname_index: i32,
    ignore_package: Option<&DottedChain>,
    dependency_type: DependencyType,
    uses: &mut NamespaceUses,
    member_access: bool,
) {
    parse_from_multiname_inner(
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
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
fn parse_from_multiname_inner(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    dependencies: &mut Vec<Dependency>,
    multiname_index: i32,
    ignore_package: Option<&DottedChain>,
    dependency_type: DependencyType,
    uses: &mut NamespaceUses,
    member_access: bool,
) {
    let pool = Avm2ConstantPool::new(abc.clone());
    let Some(multiname) = pool.get_multiname(multiname_index) else {
        return;
    };
    if let PoolMultiname::TypeName { name, params } = multiname {
        let (qname_index, params) = (*name, params.clone());
        if qname_index != 0 {
            parse_from_multiname_inner(
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                i32::try_from(qname_index).unwrap_or(0),
                ignore_package,
                dependency_type,
                uses,
                member_access,
            );
        }
        for param in params {
            if param != 0 {
                parse_from_multiname_inner(
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    dependencies,
                    i32::try_from(param).unwrap_or(0),
                    ignore_package,
                    dependency_type,
                    uses,
                    member_access,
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
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            ns_index,
            ignore_package,
            &name,
            &namespace_suffix,
            dependency_type,
            uses,
            false,
            member_access,
        );
    }
    let set_index = pool.multiname_namespace_set_index(multiname_index);
    if set_index > 0 {
        let set: Vec<u32> = pool.namespace_set(set_index).to_vec();
        let wildcard = set.len() > 1;
        for entry in set {
            parse_dependencies_from_ns(
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                i32::try_from(entry).unwrap_or(0),
                ignore_package,
                if wildcard { "*" } else { &name },
                if wildcard { "" } else { &namespace_suffix },
                dependency_type,
                uses,
                wildcard || pool.multiname_needs_name(multiname_index),
                false,
            );
        }
    }
}
