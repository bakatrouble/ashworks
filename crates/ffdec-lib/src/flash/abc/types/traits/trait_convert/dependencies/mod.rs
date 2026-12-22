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

use crate::flash::abc::types::traits::trait_convert::dependencies::class_deps::ClassDependenciesArgs;
use crate::flash::exporters::script::dependency_parser::ParseDependenciesFromMultinameArgs;
use crate::flash::exporters::script::dependency_parser::method_info::ParseDependenciesFromMethodInfoArgs;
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

/// Arguments for [`base_dependencies`].
pub(super) struct BaseDependenciesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub trait_: &'a3 Trait,
    pub script_index: i32,
    pub class_index: i32,
    pub dependencies: &'a4 mut Vec<Dependency>,
    pub ignore_package: Option<&'a5 DottedChain>,
    pub uses: &'a6 mut NamespaceUses,
}

/// Base `Trait.getDependencies` (name
/// namespace dep).
pub(super) fn base_dependencies(args: BaseDependenciesArgs<'_, '_, '_, '_, '_, '_>) {
    let BaseDependenciesArgs {
        abc_index,
        abc,
        trait_,
        script_index,
        class_index,
        dependencies,
        ignore_package,
        uses,
    } = args;
    parse_dependencies_from_multiname(ParseDependenciesFromMultinameArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        dependencies,
        multiname_index: i32::try_from(trait_.name).unwrap_or(0),
        ignore_package,
        dependency_type: DependencyType::Namespace,
        uses,
    });
}

/// Arguments for [`method_info_dependencies`].
struct MethodInfoDependenciesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub trait_: &'a3 Trait,
    pub dependencies: &'a4 mut Vec<Dependency>,
    pub ignore_package: Option<&'a5 DottedChain>,
    pub uses: &'a6 mut NamespaceUses,
    pub number_context: &'a7 mut Option<i32>,
}

fn method_info_dependencies(args: MethodInfoDependenciesArgs<'_, '_, '_, '_, '_, '_, '_>) {
    let MethodInfoDependenciesArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        trait_,
        dependencies,
        ignore_package,
        uses,
        number_context,
    } = args;
    let mut visited: Vec<i32> = Vec::new();
    parse_dependencies_from_method_info(ParseDependenciesFromMethodInfoArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        dependencies,
        ignore_package,
        method_index: i32::try_from(trait_.method_info()).unwrap_or(-1),
        uses,
        number_context,
        visited_methods: &mut visited,
    });
}

/// Arguments for [`trait_get_dependencies`].
pub struct TraitGetDependenciesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub trait_: &'a3 Trait,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub custom_namespace: Option<&'a4 str>,
    pub dependencies: &'a5 mut Vec<Dependency>,
    pub ignore_package: Option<&'a6 DottedChain>,
    pub uses: &'a7 mut NamespaceUses,
    pub number_context: &'a8 mut Option<i32>,
}

/// Dependencies of one trait (Java polymorphic
/// `Trait.getDependencies`).
pub fn trait_get_dependencies(args: TraitGetDependenciesArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let TraitGetDependenciesArgs {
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
    } = args;
    let _ = custom_namespace;
    let pool = Avm2ConstantPool::new(abc.clone());
    let own_package = trait_package(&pool, trait_);
    let effective_ignore = ignore_package.or(own_package.as_ref());
    if trait_.tag() == 4 {
        class_dependencies(ClassDependenciesArgs {
            abc,
            abc_index,
            trait_,
            script_index,
            outer_class_index: class_index,
            dependencies,
            effective_ignore,
            uses,
            number_context,
        });
    } else {
        // Every arm except the class arm first collects the base
        // trait dependencies; the catch-all uses the caller's
        // ignore-package, the named arms the effective one.
        let base_ignore = if matches!(trait_.tag(), 0 | 6 | 1..=3 | 5) {
            effective_ignore
        } else {
            ignore_package
        };
        base_dependencies(BaseDependenciesArgs {
            abc_index,
            abc,
            trait_,
            script_index,
            class_index,
            dependencies,
            ignore_package: base_ignore,
            uses,
        });
        match trait_.tag() {
            0 | 6 => parse_dependencies_from_multiname(ParseDependenciesFromMultinameArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                multiname_index: i32::try_from(trait_.type_or_target).unwrap_or(0),
                ignore_package: own_package.as_ref(),
                dependency_type: DependencyType::Signature,
                uses,
            }),
            1..=3 => method_info_dependencies(MethodInfoDependenciesArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                is_static,
                trait_,
                dependencies,
                ignore_package: effective_ignore,
                uses,
                number_context,
            }),
            5 => method_info_dependencies(MethodInfoDependenciesArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                is_static: false,
                trait_,
                dependencies,
                ignore_package: effective_ignore,
                uses,
                number_context,
            }),
            _ => {}
        }
    }
}

/// Arguments for [`traits_get_dependencies`].
pub struct TraitsGetDependenciesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub traits: &'a3 [Trait],
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub custom_namespace: Option<&'a4 str>,
    pub dependencies: &'a5 mut Vec<Dependency>,
    pub ignore_package: Option<&'a6 DottedChain>,
    pub uses: &'a7 mut NamespaceUses,
    pub number_context: &'a8 mut Option<i32>,
}

/// Dependencies of a trait list (Java
/// `Traits.getDependencies`).
pub fn traits_get_dependencies(args: TraitsGetDependenciesArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let TraitsGetDependenciesArgs {
        abc,
        abc_index,
        traits,
        script_index,
        class_index,
        is_static,
        custom_namespace,
        dependencies,
        ignore_package,
        uses,
        number_context,
    } = args;
    for trait_ in traits {
        trait_get_dependencies(TraitGetDependenciesArgs {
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
        });
    }
}
