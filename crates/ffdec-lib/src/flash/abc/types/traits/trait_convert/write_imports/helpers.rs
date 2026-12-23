// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helpers for `Trait.writeImports` (split
//! for the layout limit).

use crate::flash::exporters::script::dependency_parser::method_info::{
    ParseDependenciesFromMethodInfoInputs, ParseDependenciesFromMethodInfoOutputs,
};
use crate::flash::exporters::script::dependency_parser::method_info::{
    ParseDependenciesFromNewFunctionsInputs, ParseDependenciesFromNewFunctionsOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_parser::{
    parse_dependencies_from_method_info, parse_dependencies_from_new_functions,
};
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

const KIND_PACKAGE: i32 = 22;
const KIND_PROTECTED: i32 = 24;
const KIND_STATIC_PROTECTED: i32 = 26;

pub(super) fn abc_pos_of(abc_index: &AbcIndexing, abc: &Rc<Abc>) -> Option<usize> {
    abc_index
        .abcs()
        .iter()
        .position(|candidate| Rc::ptr_eq(candidate, abc))
}

pub(super) fn trait_plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        true,
        true,
    )
}

/// All trait names of a class and its parents
/// (Java `getAllClassTraitNames`).
pub(super) fn get_all_class_trait_names(
    abc_index: &AbcIndexing,
    abc: &Abc,
    abc_pos: Option<usize>,
    class_pos: usize,
    script_index: i32,
    is_parent: bool,
    out: &mut Vec<String>,
) {
    let (Some(instance), Some(class)) = (abc.instances.get(class_pos), abc.classes.get(class_pos))
    else {
        return;
    };
    let pool = Avm2ConstantPool::new(Rc::new(abc.clone()));
    for trait_ in &instance.traits {
        if is_parent {
            let kind =
                pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0));
            if kind != KIND_PACKAGE && kind != KIND_PROTECTED {
                continue;
            }
        }
        out.push(trait_plain_name(&pool, trait_));
    }
    for trait_ in &class.traits {
        if is_parent {
            let kind =
                pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0));
            if kind != KIND_PACKAGE && kind != KIND_STATIC_PROTECTED {
                continue;
            }
        }
        out.push(trait_plain_name(&pool, trait_));
    }
    if instance.super_name == 0 {
        return;
    }
    let super_chain = pool.multiname_get_name_with_namespace(
        i32::try_from(instance.super_name).unwrap_or(0),
        &HashSet::new(),
        true,
    );
    let Some(rec) = abc_index.find_class(&super_chain.to_raw_string(), abc_pos, Some(script_index))
    else {
        return;
    };
    let (parent_pos, parent_index, parent_script) = (rec.abc_pos, rec.index, rec.script_index);
    if let Some(parent_abc) = abc_index.abc_at(parent_pos) {
        get_all_class_trait_names(
            abc_index,
            parent_abc,
            Some(parent_pos),
            parent_index,
            parent_script.unwrap_or(-1),
            true,
            out,
        );
    }
}

pub(super) fn pool_string_id(pool: &Avm2ConstantPool, value: &str) -> i32 {
    let count = pool.get_string_count();
    for index in 0..count {
        if pool.get_string(index) == value {
            return index;
        }
    }
    -1
}

/// Read-only inputs of [`apply_method_index_filter`].
pub(super) struct ApplyMethodIndexFilterInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub pool: &'a Avm2ConstantPool,
    pub method_index: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`apply_method_index_filter`].
pub(super) struct ApplyMethodIndexFilterOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

/// Script-initializer deps + self-import
/// filtering (Java `methodIndex != -1`
/// branch of `Trait.writeImports`).
pub(super) fn apply_method_index_filter(
    inputs: &ApplyMethodIndexFilterInputs<'_>,
    outputs: &mut ApplyMethodIndexFilterOutputs<'_>,
) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let pool = inputs.pool;
    let method_index = inputs.method_index;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let ignore_package = inputs.ignore_package;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    if method_index == -1 {
        return;
    }
    let deps_from_traits: Vec<DottedChain> =
        dependencies.iter().map(|dep| dep.id().clone()).collect();
    let mut visited: Vec<i32> = Vec::new();
    parse_dependencies_from_method_info(
        &ParseDependenciesFromMethodInfoInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            is_static,
            ignore_package,
            method_index,
        },
        &mut ParseDependenciesFromMethodInfoOutputs {
            dependencies,
            uses,
            number_context,
            visited_methods: &mut visited,
        },
    );
    let mut new_function_dependencies: Vec<Dependency> = Vec::new();
    parse_dependencies_from_new_functions(
        &ParseDependenciesFromNewFunctionsInputs {
            abc_index,
            abc,
            script_index,
            class_index,
            is_static,
            ignore_package,
            method_index,
        },
        &mut ParseDependenciesFromNewFunctionsOutputs {
            dependencies: &mut new_function_dependencies,
            uses,
            number_context,
        },
    );
    let deps_from_new_functions: Vec<DottedChain> = new_function_dependencies
        .iter()
        .map(|dep| dep.id().clone())
        .collect();
    let mut types_defined: Vec<DottedChain> = Vec::new();
    let mut raw_types_defined: Vec<String> = Vec::new();
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
    {
        for trait_ in &script.traits {
            let name_idx = i32::try_from(trait_.name).unwrap_or(0);
            let kind = pool.multiname_simple_namespace_kind(name_idx);
            if kind == 22 || kind == 23 {
                let st_id = pool.multiname_get_name_with_namespace(name_idx, &HashSet::new(), true);
                raw_types_defined.push(st_id.to_raw_string());
                types_defined.push(st_id);
            }
        }
    }
    let mut index = 0_usize;
    while index < dependencies.len() {
        let id = dependencies[index].id().clone();
        if (types_defined.contains(&id) || raw_types_defined.contains(&id.get_last().to_string()))
            && !deps_from_traits.contains(&id)
            && !deps_from_new_functions.contains(&id)
        {
            dependencies.remove(index);
        } else {
            index += 1;
        }
    }
}
