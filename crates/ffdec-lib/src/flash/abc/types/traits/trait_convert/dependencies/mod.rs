// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `Trait.getDependencies`
//! hierarchy (`Trait` base +
//! `TraitSlotConst`/`TraitMethodGetterSetter`/
//! `TraitFunction`/`TraitClass` overrides +
//! `Traits.getDependencies`).
//!
//! Documented deviations: method-info
//! parsing scans raw decoded instructions
//! (see `dependency_parser::method_info`).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_parser::{
    parse_dependencies_from_method_info, parse_dependencies_from_multiname,
};
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

pub mod class_deps;

use class_deps::class_dependencies;

/// Trait package chain (Java
/// `Trait.getPackage`).
#[must_use]
pub fn trait_package(pool: &Avm2ConstantPool, trait_: &Trait) -> Option<DottedChain> {
    pool.multiname_simple_namespace_name(i32::try_from(trait_.name).unwrap_or(0))
}

/// Base `Trait.getDependencies` (name
/// namespace dep).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn base_dependencies(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    trait_: &Trait,
    script_index: i32,
    class_index: i32,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
) {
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

#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
fn method_info_dependencies(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    trait_: &Trait,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
    number_context: &mut Option<i32>,
) {
    let mut visited: Vec<i32> = Vec::new();
    parse_dependencies_from_method_info(
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        dependencies,
        ignore_package,
        i32::try_from(trait_.method_info()).unwrap_or(-1),
        uses,
        number_context,
        &mut visited,
    );
}

/// Dependencies of one trait (Java polymorphic
/// `Trait.getDependencies`).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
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
    number_context: &mut Option<i32>,
) {
    let _ = custom_namespace;
    let pool = Avm2ConstantPool::new(abc.clone());
    let own_package = trait_package(&pool, trait_);
    let effective_ignore = ignore_package.or(own_package.as_ref());
    match trait_.tag() {
        0 | 6 => {
            base_dependencies(
                abc_index,
                abc,
                trait_,
                script_index,
                class_index,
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
                abc_index,
                abc,
                trait_,
                script_index,
                class_index,
                dependencies,
                effective_ignore,
                uses,
            );
            method_info_dependencies(
                abc_index,
                abc,
                script_index,
                class_index,
                is_static,
                trait_,
                dependencies,
                effective_ignore,
                uses,
                number_context,
            );
        }
        5 => {
            base_dependencies(
                abc_index,
                abc,
                trait_,
                script_index,
                class_index,
                dependencies,
                effective_ignore,
                uses,
            );
            method_info_dependencies(
                abc_index,
                abc,
                script_index,
                class_index,
                false,
                trait_,
                dependencies,
                effective_ignore,
                uses,
                number_context,
            );
        }
        4 => class_dependencies(
            abc,
            abc_index,
            trait_,
            script_index,
            class_index,
            dependencies,
            effective_ignore,
            uses,
            number_context,
        ),
        _ => {
            base_dependencies(
                abc_index,
                abc,
                trait_,
                script_index,
                class_index,
                dependencies,
                ignore_package,
                uses,
            );
        }
    }
}

/// Dependencies of a trait list (Java
/// `Traits.getDependencies`).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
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
    number_context: &mut Option<i32>,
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
            number_context,
        );
    }
}
