// SPDX-License-Identifier: LGPL-3.0-or-later
//! `TraitClass.getDependencies` (split of
//! `dependencies` for the layout limit).

use crate::flash::abc::types::traits::trait_convert::dependencies::BaseDependenciesInputs;
use crate::flash::abc::types::traits::trait_convert::dependencies::{
    TraitsGetDependenciesInputs, TraitsGetDependenciesOutputs,
};
use crate::flash::exporters::script::dependency_parser::method_info::{
    ParseDependenciesFromMethodInfoInputs, ParseDependenciesFromMethodInfoOutputs,
};
use crate::flash::exporters::script::dependency_parser::{
    ParseDependenciesFromMultinameInputs, ParseDependenciesFromMultinameOutputs,
};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Class, Instance, Trait};

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_parser::{
    parse_dependencies_from_method_info, parse_dependencies_from_multiname,
};
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

use super::base_dependencies;
use super::traits_get_dependencies;

/// Arguments for [`class_hierarchy_deps`].
struct ClassHierarchyDepsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
}

/// Superclass/interface dependency phase of
/// [`class_dependencies`].
fn class_hierarchy_deps(
    args: ClassHierarchyDepsInputs,
    instance: &Instance,
    package_name: Option<&DottedChain>,
) {
    let ClassHierarchyDepsInputs {
        abc,
        abc_index,
        script_index,
        outer_class_index,
        dependencies,
        uses,
    } = args;
    if instance.super_name > 0 {
        parse_dependencies_from_multiname(
            &ParseDependenciesFromMultinameInputs {
                abc_index,
                abc,
                script_index,
                class_index: outer_class_index,
                multiname_index: i32::try_from(instance.super_name).unwrap_or(0),
                ignore_package: package_name,
                dependency_type: DependencyType::Inheritance,
            },
            &mut ParseDependenciesFromMultinameOutputs { dependencies, uses },
        );
    }
    for interface in &instance.interfaces {
        parse_dependencies_from_multiname(
            &ParseDependenciesFromMultinameInputs {
                abc_index,
                abc,
                script_index,
                class_index: outer_class_index,
                multiname_index: i32::try_from(*interface).unwrap_or(0),
                ignore_package: package_name,
                dependency_type: DependencyType::Inheritance,
            },
            &mut ParseDependenciesFromMultinameOutputs { dependencies, uses },
        );
    }
}

/// Read-only inputs of [`class_dependencies`].
pub(super) struct ClassDependenciesInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub effective_ignore: Option<&'a DottedChain>,
}

/// Mutable outputs of [`class_dependencies`].
pub(super) struct ClassDependenciesOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

/// Read-only inputs of [`class_member_deps`].
pub(super) struct ClassMemberDepsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub class_index: i32,
    pub instance: &'a Instance,
    pub class: &'a Class,
    pub package_name: &'a Option<DottedChain>,
}

/// Mutable outputs of [`class_member_deps`].
pub(super) struct ClassMemberDepsOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

pub(super) fn class_dependencies(
    inputs: &ClassDependenciesInputs<'_>,
    outputs: &mut ClassDependenciesOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let trait_ = inputs.trait_;
    let script_index = inputs.script_index;
    let outer_class_index = inputs.outer_class_index;
    let effective_ignore = inputs.effective_ignore;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    base_dependencies(BaseDependenciesInputs {
        abc_index,
        abc,
        trait_,
        script_index,
        class_index: -1,
        dependencies,
        ignore_package: effective_ignore,
        uses,
    });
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
    class_member_deps(
        &ClassMemberDepsInputs {
            abc,
            abc_index,
            script_index,
            outer_class_index,
            class_index,
            instance: &instance,
            class: &class,
            package_name: &package_name,
        },
        &mut ClassMemberDepsOutputs {
            dependencies,
            uses,
            number_context,
        },
    );
}

/// Member dependency phases of [`class_dependencies`]:
/// hierarchy, trait walks, and initializers for the
/// class and instance sides.
fn class_member_deps(inputs: &ClassMemberDepsInputs<'_>, outputs: &mut ClassMemberDepsOutputs<'_>) {
    let ClassMemberDepsInputs {
        abc,
        abc_index,
        script_index,
        outer_class_index,
        class_index,
        instance,
        class,
        package_name,
    } = *inputs;
    class_hierarchy_deps(
        ClassHierarchyDepsInputs {
            abc,
            abc_index,
            script_index,
            outer_class_index,
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
        },
        instance,
        package_name.as_ref(),
    );
    traits_get_dependencies(
        &TraitsGetDependenciesInputs {
            abc,
            abc_index,
            traits: &class.traits,
            script_index,
            class_index,
            is_static: true,
            custom_namespace: None,
            ignore_package: package_name.as_ref(),
        },
        &mut TraitsGetDependenciesOutputs {
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
            number_context: &mut *outputs.number_context,
        },
    );
    // Static initializer.
    parse_initialiser(
        &ParseInitialiserInputs {
            abc,
            abc_index,
            script_index,
            class_index,
            is_static: true,
            method: class.init_method,
            ignore_package: package_name.as_ref(),
        },
        &mut ParseInitialiserOutputs {
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
            number_context: &mut *outputs.number_context,
        },
    );
    super::class_member_deps::class_instance_deps(inputs, outputs);
    parse_script_init_static_vars(
        &ParseScriptInitStaticVarsInputs {
            abc,
            abc_index,
            script_index,
            class_index,
            traits: &class.traits,
            ignore_package: package_name.as_ref(),
        },
        &mut ParseScriptInitStaticVarsOutputs {
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
            number_context: &mut *outputs.number_context,
        },
    );
}

/// Read-only inputs of [`parse_script_init_static_vars`].
struct ParseScriptInitStaticVarsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub script_index: i32,
    pub class_index: i32,
    pub traits: &'a [Trait],
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`parse_script_init_static_vars`].
struct ParseScriptInitStaticVarsOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

fn parse_script_init_static_vars(
    inputs: &ParseScriptInitStaticVarsInputs<'_>,
    outputs: &mut ParseScriptInitStaticVarsOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let traits = inputs.traits;
    let ignore_package = inputs.ignore_package;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    // Haxe initializes static vars in the
    // script initializer.
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
        && script_initializer_sets_static_var(abc, script.init_method, traits)
    {
        let mut visited: Vec<i32> = Vec::new();
        parse_dependencies_from_method_info(
            &ParseDependenciesFromMethodInfoInputs {
                abc_index,
                abc,
                script_index,
                class_index,
                is_static: true,
                ignore_package,
                method_index: i32::try_from(script.init_method).unwrap_or(-1),
            },
            &mut ParseDependenciesFromMethodInfoOutputs {
                dependencies,
                uses,
                number_context,
                visited_methods: &mut visited,
            },
        );
    }
}

/// Read-only inputs of [`parse_initialiser`].
pub(super) struct ParseInitialiserInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub method: u32,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`parse_initialiser`].
pub(super) struct ParseInitialiserOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

pub(super) fn parse_initialiser(
    inputs: &ParseInitialiserInputs<'_>,
    outputs: &mut ParseInitialiserOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let method = inputs.method;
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
            method_index: i32::try_from(method).unwrap_or(-1),
        },
        &mut ParseDependenciesFromMethodInfoOutputs {
            dependencies,
            uses,
            number_context,
            visited_methods: &mut visited,
        },
    );
}

/// Whether the script initializer writes a
/// static slot/const (Java
/// `scriptInitializerSetsStaticVar`).
fn script_initializer_sets_static_var(abc: &Rc<Abc>, script_init: u32, traits: &[Trait]) -> bool {
    let Some(body) = abc.bodies.iter().find(|body| body.method == script_init) else {
        return false;
    };
    let static_names: Vec<u32> = traits
        .iter()
        .filter(|trait_| trait_.tag() == 0 || trait_.tag() == 6)
        .map(|trait_| trait_.name)
        .collect();
    if static_names.is_empty() {
        return false;
    }
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    code.code.iter().any(|ins| {
        (ins.definition.code == op::InitProperty || ins.definition.code == op::SetProperty)
            && ins.operands.first().is_some_and(|operand| {
                u32::try_from(*operand).is_ok_and(|value| static_names.contains(&value))
            })
    })
}
