// SPDX-License-Identifier: LGPL-3.0-or-later
//! `TraitClass.getDependencies` (split of
//! `dependencies` for the layout limit).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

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

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn class_dependencies(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    script_index: i32,
    outer_class_index: i32,
    dependencies: &mut Vec<Dependency>,
    effective_ignore: Option<&DottedChain>,
    uses: &mut NamespaceUses,
    number_context: &mut Option<i32>,
) {
    base_dependencies(
        abc_index,
        abc,
        trait_,
        script_index,
        -1,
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
        None,
        dependencies,
        package_name.as_ref(),
        uses,
        number_context,
    );
    // Static initializer.
    parse_initialiser(
        abc,
        abc_index,
        script_index,
        class_index,
        true,
        class.init_method,
        dependencies,
        package_name.as_ref(),
        uses,
        number_context,
    );
    traits_get_dependencies(
        abc,
        abc_index,
        &instance.traits,
        script_index,
        class_index,
        false,
        None,
        dependencies,
        package_name.as_ref(),
        uses,
        number_context,
    );
    // Instance initializer.
    parse_initialiser(
        abc,
        abc_index,
        script_index,
        class_index,
        false,
        instance.init_method,
        dependencies,
        package_name.as_ref(),
        uses,
        number_context,
    );
    parse_script_init_static_vars(
        abc,
        abc_index,
        script_index,
        class_index,
        &class.traits,
        dependencies,
        package_name.as_ref(),
        uses,
        number_context,
    );
}

#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
fn parse_script_init_static_vars(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    script_index: i32,
    class_index: i32,
    traits: &[Trait],
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    uses: &mut NamespaceUses,
    number_context: &mut Option<i32>,
) {
    // Haxe initializes static vars in the
    // script initializer.
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
        && script_initializer_sets_static_var(abc, script.init_method, traits)
    {
        let mut visited: Vec<i32> = Vec::new();
        parse_dependencies_from_method_info(
            abc_index,
            abc,
            script_index,
            class_index,
            true,
            dependencies,
            ignore_package,
            i32::try_from(script.init_method).unwrap_or(-1),
            uses,
            number_context,
            &mut visited,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
fn parse_initialiser(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    method: u32,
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
        i32::try_from(method).unwrap_or(-1),
        uses,
        number_context,
        &mut visited,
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
