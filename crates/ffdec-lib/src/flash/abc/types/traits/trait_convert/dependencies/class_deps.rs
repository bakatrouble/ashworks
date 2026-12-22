// SPDX-License-Identifier: LGPL-3.0-or-later
//! `TraitClass.getDependencies` (split of
//! `dependencies` for the layout limit).

use crate::flash::abc::types::traits::trait_convert::dependencies::BaseDependenciesArgs;
use crate::flash::abc::types::traits::trait_convert::dependencies::TraitsGetDependenciesArgs;
use crate::flash::exporters::script::dependency_parser::ParseDependenciesFromMultinameArgs;
use crate::flash::exporters::script::dependency_parser::method_info::ParseDependenciesFromMethodInfoArgs;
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

/// Arguments for [`class_dependencies`].
/// Arguments for [`class_hierarchy_deps`].
struct ClassHierarchyDepsArgs<'a1, 'a2, 'a3, 'a4> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub uses: &'a4 mut NamespaceUses,
}

/// Superclass/interface dependency phase of
/// [`class_dependencies`].
fn class_hierarchy_deps(
    args: ClassHierarchyDepsArgs<'_, '_, '_, '_>,
    instance: &Instance,
    package_name: Option<&DottedChain>,
) {
    let ClassHierarchyDepsArgs {
        abc,
        abc_index,
        script_index,
        outer_class_index,
        dependencies,
        uses,
    } = args;
    if instance.super_name > 0 {
        parse_dependencies_from_multiname(ParseDependenciesFromMultinameArgs {
            abc_index,
            abc,
            script_index,
            class_index: outer_class_index,
            dependencies,
            multiname_index: i32::try_from(instance.super_name).unwrap_or(0),
            ignore_package: package_name,
            dependency_type: DependencyType::Inheritance,
            uses,
        });
    }
    for interface in &instance.interfaces {
        parse_dependencies_from_multiname(ParseDependenciesFromMultinameArgs {
            abc_index,
            abc,
            script_index,
            class_index: outer_class_index,
            dependencies,
            multiname_index: i32::try_from(*interface).unwrap_or(0),
            ignore_package: package_name,
            dependency_type: DependencyType::Inheritance,
            uses,
        });
    }
}

pub(super) struct ClassDependenciesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub trait_: &'a3 Trait,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub dependencies: &'a4 mut Vec<Dependency>,
    pub effective_ignore: Option<&'a5 DottedChain>,
    pub uses: &'a6 mut NamespaceUses,
    pub number_context: &'a7 mut Option<i32>,
}

/// Arguments for [`class_member_deps`].
struct ClassMemberDepsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub script_index: i32,
    pub outer_class_index: i32,
    pub class_index: i32,
    pub instance: &'a3 Instance,
    pub class: &'a4 Class,
    pub package_name: &'a5 Option<DottedChain>,
    pub dependencies: &'a6 mut Vec<Dependency>,
    pub uses: &'a7 mut NamespaceUses,
    pub number_context: &'a8 mut Option<i32>,
}

pub(super) fn class_dependencies(args: ClassDependenciesArgs<'_, '_, '_, '_, '_, '_, '_>) {
    let ClassDependenciesArgs {
        abc,
        abc_index,
        trait_,
        script_index,
        outer_class_index,
        dependencies,
        effective_ignore,
        uses,
        number_context,
    } = args;
    base_dependencies(BaseDependenciesArgs {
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
    class_member_deps(ClassMemberDepsArgs {
        abc,
        abc_index,
        script_index,
        outer_class_index,
        class_index,
        instance: &instance,
        class: &class,
        package_name: &package_name,
        dependencies,
        uses,
        number_context,
    });
}

/// Member dependency phases of [`class_dependencies`]:
/// hierarchy, trait walks, and initializers for the
/// class and instance sides.
fn class_member_deps(args: ClassMemberDepsArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let ClassMemberDepsArgs {
        abc,
        abc_index,
        script_index,
        outer_class_index,
        class_index,
        instance,
        class,
        package_name,
        dependencies,
        uses,
        number_context,
    } = args;
    class_hierarchy_deps(
        ClassHierarchyDepsArgs {
            abc,
            abc_index,
            script_index,
            outer_class_index,
            dependencies: &mut *dependencies,
            uses: &mut *uses,
        },
        instance,
        package_name.as_ref(),
    );
    traits_get_dependencies(TraitsGetDependenciesArgs {
        abc,
        abc_index,
        traits: &class.traits,
        script_index,
        class_index,
        is_static: true,
        custom_namespace: None,
        dependencies,
        ignore_package: package_name.as_ref(),
        uses,
        number_context,
    });
    // Static initializer.
    parse_initialiser(ParseInitialiserArgs {
        abc,
        abc_index,
        script_index,
        class_index,
        is_static: true,
        method: class.init_method,
        dependencies,
        ignore_package: package_name.as_ref(),
        uses,
        number_context,
    });
    traits_get_dependencies(TraitsGetDependenciesArgs {
        abc,
        abc_index,
        traits: &instance.traits,
        script_index,
        class_index,
        is_static: false,
        custom_namespace: None,
        dependencies,
        ignore_package: package_name.as_ref(),
        uses,
        number_context,
    });
    // Instance initializer.
    parse_initialiser(ParseInitialiserArgs {
        abc,
        abc_index,
        script_index,
        class_index,
        is_static: false,
        method: instance.init_method,
        dependencies,
        ignore_package: package_name.as_ref(),
        uses,
        number_context,
    });
    parse_script_init_static_vars(ParseScriptInitStaticVarsArgs {
        abc,
        abc_index,
        script_index,
        class_index,
        traits: &class.traits,
        dependencies,
        ignore_package: package_name.as_ref(),
        uses,
        number_context,
    });
}

/// Arguments for [`parse_script_init_static_vars`].
struct ParseScriptInitStaticVarsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub script_index: i32,
    pub class_index: i32,
    pub traits: &'a3 [Trait],
    pub dependencies: &'a4 mut Vec<Dependency>,
    pub ignore_package: Option<&'a5 DottedChain>,
    pub uses: &'a6 mut NamespaceUses,
    pub number_context: &'a7 mut Option<i32>,
}

fn parse_script_init_static_vars(args: ParseScriptInitStaticVarsArgs<'_, '_, '_, '_, '_, '_, '_>) {
    let ParseScriptInitStaticVarsArgs {
        abc,
        abc_index,
        script_index,
        class_index,
        traits,
        dependencies,
        ignore_package,
        uses,
        number_context,
    } = args;
    // Haxe initializes static vars in the
    // script initializer.
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
        && script_initializer_sets_static_var(abc, script.init_method, traits)
    {
        let mut visited: Vec<i32> = Vec::new();
        parse_dependencies_from_method_info(ParseDependenciesFromMethodInfoArgs {
            abc_index,
            abc,
            script_index,
            class_index,
            is_static: true,
            dependencies,
            ignore_package,
            method_index: i32::try_from(script.init_method).unwrap_or(-1),
            uses,
            number_context,
            visited_methods: &mut visited,
        });
    }
}

/// Arguments for [`parse_initialiser`].
struct ParseInitialiserArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub method: u32,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub uses: &'a5 mut NamespaceUses,
    pub number_context: &'a6 mut Option<i32>,
}

fn parse_initialiser(args: ParseInitialiserArgs<'_, '_, '_, '_, '_, '_>) {
    let ParseInitialiserArgs {
        abc,
        abc_index,
        script_index,
        class_index,
        is_static,
        method,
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
        method_index: i32::try_from(method).unwrap_or(-1),
        uses,
        number_context,
        visited_methods: &mut visited,
    });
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
