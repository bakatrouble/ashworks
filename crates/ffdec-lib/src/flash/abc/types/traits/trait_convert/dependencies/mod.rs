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

use crate::flash::abc::types::traits::trait_convert::dependencies::class_deps::{
    ClassDependenciesInputs, ClassDependenciesOutputs,
};
use crate::flash::exporters::script::dependency_parser::method_info::{
    ParseDependenciesFromMethodInfoInputs, ParseDependenciesFromMethodInfoOutputs,
};
use crate::flash::exporters::script::dependency_parser::{
    ParseDependenciesFromMultinameInputs, ParseDependenciesFromMultinameOutputs,
};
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
mod class_member_deps;

use class_deps::class_dependencies;

/// Trait package chain (Java
/// `Trait.getPackage`).
#[must_use]
pub fn trait_package(pool: &Avm2ConstantPool, trait_: &Trait) -> Option<DottedChain> {
    pool.multiname_simple_namespace_name(i32::try_from(trait_.name).unwrap_or(0))
}

/// Arguments for [`base_dependencies`].
pub(super) struct BaseDependenciesInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub trait_: &'a Trait,
    pub script_index: i32,
    pub class_index: i32,
    pub dependencies: &'a mut Vec<Dependency>,
    pub ignore_package: Option<&'a DottedChain>,
    pub uses: &'a mut NamespaceUses,
}

/// Base `Trait.getDependencies` (name
/// namespace dep).
pub(super) fn base_dependencies(args: BaseDependenciesInputs) {
    let BaseDependenciesInputs {
        abc_index,
        abc,
        trait_,
        script_index,
        class_index,
        dependencies,
        ignore_package,
        uses,
    } = args;
    parse_dependencies_from_multiname(
        &ParseDependenciesFromMultinameInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            multiname_index: i32::try_from(trait_.name).unwrap_or(0),
            ignore_package,
            dependency_type: DependencyType::Namespace,
        },
        &mut ParseDependenciesFromMultinameOutputs { dependencies, uses },
    );
}

/// Read-only inputs of [`method_info_dependencies`].
struct MethodInfoDependenciesInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub trait_: &'a Trait,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`method_info_dependencies`].
struct MethodInfoDependenciesOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

fn method_info_dependencies(
    inputs: &MethodInfoDependenciesInputs<'_>,
    outputs: &mut MethodInfoDependenciesOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let trait_ = inputs.trait_;
    let ignore_package = inputs.ignore_package;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    let mut visited: Vec<i32> = Vec::new();
    parse_dependencies_from_method_info(
        &ParseDependenciesFromMethodInfoInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            is_static,
            ignore_package,
            method_index: i32::try_from(trait_.method_info()).unwrap_or(-1),
        },
        &mut ParseDependenciesFromMethodInfoOutputs {
            dependencies,
            uses,
            number_context,
            visited_methods: &mut visited,
        },
    );
}

/// Read-only inputs of [`trait_get_dependencies`].
pub struct TraitGetDependenciesInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub custom_namespace: Option<&'a str>,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`trait_get_dependencies`].
pub struct TraitGetDependenciesOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

/// Dependencies of one trait (Java polymorphic
/// `Trait.getDependencies`).
pub fn trait_get_dependencies(
    inputs: &TraitGetDependenciesInputs<'_>,
    outputs: &mut TraitGetDependenciesOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let trait_ = inputs.trait_;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let custom_namespace = inputs.custom_namespace;
    let ignore_package = inputs.ignore_package;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    let _ = custom_namespace;
    let pool = Avm2ConstantPool::new(abc.clone());
    let own_package = trait_package(&pool, trait_);
    let effective_ignore = ignore_package.or(own_package.as_ref());
    if trait_.tag() == 4 {
        class_dependencies(
            &ClassDependenciesInputs {
                abc,
                abc_index,
                trait_,
                script_index,
                outer_class_index: class_index,
                effective_ignore,
            },
            &mut ClassDependenciesOutputs {
                dependencies,
                uses,
                number_context,
            },
        );
    } else {
        // Every arm except the class arm first collects the base
        // trait dependencies; the catch-all uses the caller's
        // ignore-package, the named arms the effective one.
        let base_ignore = if matches!(trait_.tag(), 0 | 6 | 1..=3 | 5) {
            effective_ignore
        } else {
            ignore_package
        };
        base_dependencies(BaseDependenciesInputs {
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
            0 | 6 => parse_dependencies_from_multiname(
                &ParseDependenciesFromMultinameInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    multiname_index: i32::try_from(trait_.type_or_target).unwrap_or(0),
                    ignore_package: own_package.as_ref(),
                    dependency_type: DependencyType::Signature,
                },
                &mut ParseDependenciesFromMultinameOutputs { dependencies, uses },
            ),
            1..=3 => method_info_dependencies(
                &MethodInfoDependenciesInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    is_static,
                    trait_,
                    ignore_package: effective_ignore,
                },
                &mut MethodInfoDependenciesOutputs {
                    dependencies,
                    uses,
                    number_context,
                },
            ),
            5 => method_info_dependencies(
                &MethodInfoDependenciesInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    is_static: false,
                    trait_,
                    ignore_package: effective_ignore,
                },
                &mut MethodInfoDependenciesOutputs {
                    dependencies,
                    uses,
                    number_context,
                },
            ),
            _ => {}
        }
    }
}

/// Read-only inputs of [`traits_get_dependencies`].
pub struct TraitsGetDependenciesInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub traits: &'a [Trait],
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub custom_namespace: Option<&'a str>,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`traits_get_dependencies`].
pub struct TraitsGetDependenciesOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

/// Dependencies of a trait list (Java
/// `Traits.getDependencies`).
pub fn traits_get_dependencies(
    inputs: &TraitsGetDependenciesInputs<'_>,
    outputs: &mut TraitsGetDependenciesOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let traits = inputs.traits;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let custom_namespace = inputs.custom_namespace;
    let ignore_package = inputs.ignore_package;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    for trait_ in traits {
        trait_get_dependencies(
            &TraitGetDependenciesInputs {
                abc,
                abc_index,
                trait_,
                script_index,
                class_index,
                is_static,
                custom_namespace,
                ignore_package,
            },
            &mut TraitGetDependenciesOutputs {
                dependencies,
                uses,
                number_context,
            },
        );
    }
}
