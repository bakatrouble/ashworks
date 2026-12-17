// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of the `Trait.getDependencies`
//! hierarchy (`Trait` base +
//! `TraitSlotConst`/`TraitMethodGetterSetter`/
//! `TraitFunction`/`TraitClass` overrides +
//! `Traits.getDependencies`).
//!
//! Documented deviations:
//! - `parseDependenciesFromMethodInfo` calls
//!   (method/function bodies, cinit/iinit,
//!   script-init static-var scan) are deferred
//!   to the DependencyParser method-info slice;
//!   signature/namespace/inheritance deps are
//!   collected here.
//! - Java's `numberContextRef` (use-number
//!   context) is always unset until that
//!   slice, so it is not threaded.

use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_parser::parse_dependencies_from_multiname;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

/// Trait package chain (Java
/// `Trait.getPackage`).
#[must_use]
pub fn trait_package(pool: &Avm2ConstantPool, trait_: &Trait) -> Option<DottedChain> {
    pool.multiname_simple_namespace_name(i32::try_from(trait_.name).unwrap_or(0))
}

/// Base `Trait.getDependencies` (name
/// namespace dep).
#[allow(
    clippy::too_many_arguments,
    reason = "Java getDependencies arity mirrors the upstream signature"
)]
fn base_dependencies(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    script_index: i32,
    class_index: i32,
    custom_namespace: Option<&str>,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
) {
    // Java derives `customNamespace` here and
    // passes it as the parser's ignoredCustom
    // (unused in the core overload).
    let _ = custom_namespace;
    parse_dependencies_from_multiname(
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        i32::try_from(trait_.name).unwrap_or(0),
        ignore_package,
        DependencyType::Namespace,
        uses,
    );
}

/// Dependencies of one trait (Java polymorphic
/// `Trait.getDependencies` core).
#[allow(
    clippy::too_many_arguments,
    reason = "Java getDependencies arity mirrors the upstream signature"
)]
pub fn trait_get_dependencies(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    custom_namespace: Option<&str>,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
) {
    let pool = Avm2ConstantPool::new(abc.clone());
    let own_package = trait_package(&pool, trait_);
    let effective_ignore = ignore_package.or(own_package.as_ref());
    match trait_.tag() {
        0 | 6 => {
            base_dependencies(
                abc,
                abc_index,
                trait_,
                script_index,
                class_index,
                custom_namespace,
                dependencies,
                effective_ignore,
                uses,
            );
            parse_dependencies_from_multiname(
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                i32::try_from(trait_.type_or_target).unwrap_or(0),
                own_package.as_ref(),
                DependencyType::Signature,
                uses,
            );
        }
        1..=3 => {
            base_dependencies(
                abc,
                abc_index,
                trait_,
                script_index,
                class_index,
                custom_namespace,
                dependencies,
                effective_ignore,
                uses,
            );
            // Method-info bodies deferred (see
            // module doc).
            let _ = is_static;
        }
        5 => {
            base_dependencies(
                abc,
                abc_index,
                trait_,
                script_index,
                class_index,
                custom_namespace,
                dependencies,
                effective_ignore,
                uses,
            );
            // Method-info bodies deferred (see
            // module doc).
        }
        4 => class_dependencies(
            abc,
            abc_index,
            trait_,
            script_index,
            class_index,
            custom_namespace,
            dependencies,
            effective_ignore,
            uses,
        ),
        _ => {
            base_dependencies(
                abc,
                abc_index,
                trait_,
                script_index,
                class_index,
                custom_namespace,
                dependencies,
                ignore_package,
                uses,
            );
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Java getDependencies arity mirrors the upstream signature"
)]
fn class_dependencies(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    script_index: i32,
    outer_class_index: i32,
    custom_namespace: Option<&str>,
    dependencies: &mut Vec<Dependency>,
    effective_ignore: Option<&DottedChain>,
    uses: &mut NamespaceUses,
) {
    base_dependencies(
        abc,
        abc_index,
        trait_,
        script_index,
        -1,
        custom_namespace,
        dependencies,
        effective_ignore,
        uses,
    );
    let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
    let (Some(instance), Some(class)) = (abc.instances.get(class_pos), abc.classes.get(class_pos))
    else {
        return;
    };
    let instance = instance.clone();
    let class = class.clone();
    let pool = Avm2ConstantPool::new(abc.clone());
    let package_name = pool
        .multiname_namespace(i32::try_from(instance.name).unwrap_or(0))
        .map(|(_, name_idx)| pool.namespace_name(name_idx));
    let class_index = i32::try_from(class_pos).unwrap_or(i32::MAX);
    if instance.super_name > 0 {
        parse_dependencies_from_multiname(
            abc_index,
            abc,
            script_index,
            outer_class_index,
            dependencies,
            i32::try_from(instance.super_name).unwrap_or(0),
            package_name.as_ref(),
            DependencyType::Inheritance,
            uses,
        );
    }
    for interface in &instance.interfaces {
        parse_dependencies_from_multiname(
            abc_index,
            abc,
            script_index,
            outer_class_index,
            dependencies,
            i32::try_from(*interface).unwrap_or(0),
            package_name.as_ref(),
            DependencyType::Inheritance,
            uses,
        );
    }
    traits_get_dependencies(
        abc,
        abc_index,
        &class.traits,
        script_index,
        class_index,
        true,
        custom_namespace,
        dependencies,
        package_name.as_ref(),
        uses,
    );
    traits_get_dependencies(
        abc,
        abc_index,
        &instance.traits,
        script_index,
        class_index,
        false,
        custom_namespace,
        dependencies,
        package_name.as_ref(),
        uses,
    );
    // cinit/iinit method-info deps and the
    // script-init static-var scan are deferred
    // (see module doc).
}

/// Dependencies of a trait list (Java
/// `Traits.getDependencies`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java getDependencies arity mirrors the upstream signature"
)]
pub fn traits_get_dependencies(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    traits: &[Trait],
    script_index: i32,
    class_index: i32,
    is_static: bool,
    custom_namespace: Option<&str>,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
) {
    for trait_ in traits {
        trait_get_dependencies(
            abc,
            abc_index,
            trait_,
            script_index,
            class_index,
            is_static,
            custom_namespace,
            dependencies,
            ignore_package,
            uses,
        );
    }
}
