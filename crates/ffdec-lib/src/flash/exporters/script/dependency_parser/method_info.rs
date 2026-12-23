// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `DependencyParser`
//! method-info parsing
//! (`parseDependenciesFromMethodInfo` /
//! `parseDependenciesFromNewFunctionsInMethodInfo`
//! / call-property return types / type items).
//!
//! Documented deviations:
//! - Java scans the converted body
//!   (`convertMethodBodyCanUseLast`, with
//!   deobfuscation); the port scans the raw
//!   decoded instruction stream (deobfuscators
//!   deferred port-wide). `convertException`
//!   bodies therefore still contribute deps.
//! - Call-property return types resolve over
//!   the port's `TypeRef` adapter instead of
//!   `GraphTargetItem` TypeItems; generic
//!   `ApplyType` unwrapping collapses to the
//!   base chain.

use crate::flash::abc::types::traits::trait_convert::dependencies::{
    TraitsGetDependenciesInputs, TraitsGetDependenciesOutputs,
};
use crate::flash::exporters::script::dependency_parser::scan::{
    ScanInstructionsInputs, ScanInstructionsOutputs,
};
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::traits_get_dependencies;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

fn lookup_body_by_index(
    abc: &Abc,
    method_index: u32,
) -> Option<&ash_abc_core::structured::MethodBody> {
    abc.bodies.iter().find(|body| body.method == method_index)
}

fn decode(abc: &Rc<Abc>, method_index: u32) -> Option<Avm2Code> {
    let body = lookup_body_by_index(abc, method_index)?;
    Some(Avm2Code::from_code_bytes(&body.code, Some(body)))
}

/// Read-only inputs of [`parse_dependencies_from_new_functions`].
pub struct ParseDependenciesFromNewFunctionsInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
    pub method_index: i32,
}

/// Mutable outputs of [`parse_dependencies_from_new_functions`].
pub struct ParseDependenciesFromNewFunctionsOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
}

/// Dependencies from nested newfunction bodies
/// (Java `parseDependenciesFromNewFunctionsInMethodInfo`).
pub fn parse_dependencies_from_new_functions(
    inputs: &ParseDependenciesFromNewFunctionsInputs<'_>,
    outputs: &mut ParseDependenciesFromNewFunctionsOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let ignore_package = inputs.ignore_package;
    let method_index = inputs.method_index;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    if method_index < 0 || usize::try_from(method_index).unwrap_or(usize::MAX) >= abc.methods.len()
    {
        return;
    }
    let Some(code) = decode(abc, u32::try_from(method_index).unwrap_or(0)) else {
        return;
    };
    let method_u32 = u32::try_from(method_index).unwrap_or(0);
    let mut visited: Vec<i32> = Vec::new();
    for ins in &code.code {
        if ins.definition.code == op::NewFunction {
            let target = ins.operands.first().copied().unwrap_or(0);
            if target != i32::try_from(method_u32).unwrap_or(-1) && !visited.contains(&target) {
                parse_dependencies_from_method_info(
                    &ParseDependenciesFromMethodInfoInputs {
                        abc_index,
                        abc,
                        script_index,
                        class_index,
                        is_static,
                        ignore_package,
                        method_index: target,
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
    }
}

/// Read-only inputs of [`parse_dependencies_from_method_info`].
pub struct ParseDependenciesFromMethodInfoInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
    pub method_index: i32,
}

/// Mutable outputs of [`parse_dependencies_from_method_info`].
pub struct ParseDependenciesFromMethodInfoOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
    pub visited_methods: &'a mut Vec<i32>,
}

/// Dependencies from a method signature and
/// body (Java `parseDependenciesFromMethodInfo`).
pub fn parse_dependencies_from_method_info(
    inputs: &ParseDependenciesFromMethodInfoInputs<'_>,
    outputs: &mut ParseDependenciesFromMethodInfoOutputs<'_>,
) {
    let ParseDependenciesFromMethodInfoInputs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static: _is_static,
        ignore_package,
        method_index,
    } = *inputs;
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    else {
        return;
    };
    let method = method.clone();
    outputs.visited_methods.push(method_index);
    if method.return_type != 0 {
        super::parse_dependencies_from_multiname(
            &super::ParseDependenciesFromMultinameInputs {
                abc_index,
                abc,
                script_index,
                class_index,
                multiname_index: i32::try_from(method.return_type).unwrap_or(0),
                ignore_package,
                dependency_type: DependencyType::Signature,
            },
            &mut super::ParseDependenciesFromMultinameOutputs {
                dependencies: &mut *outputs.dependencies,
                uses: &mut *outputs.uses,
            },
        );
    }
    for param in &method.params {
        if *param != 0 {
            super::parse_dependencies_from_multiname(
                &super::ParseDependenciesFromMultinameInputs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    multiname_index: i32::try_from(*param).unwrap_or(0),
                    ignore_package,
                    dependency_type: DependencyType::Signature,
                },
                &mut super::ParseDependenciesFromMultinameOutputs {
                    dependencies: &mut *outputs.dependencies,
                    uses: &mut *outputs.uses,
                },
            );
        }
    }

    parse_method_body_deps(inputs, outputs);
}

/// Body/exception dependency phases of
/// [`parse_dependencies_from_method_info`].
fn parse_method_body_deps(
    inputs: &ParseDependenciesFromMethodInfoInputs<'_>,
    outputs: &mut ParseDependenciesFromMethodInfoOutputs<'_>,
) {
    let ParseDependenciesFromMethodInfoInputs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        ignore_package,
        method_index,
    } = *inputs;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    let visited_methods = &mut *outputs.visited_methods;
    let method_u32 = u32::try_from(method_index).unwrap_or(0);
    let Some(body) = lookup_body_by_index(abc, method_u32).cloned() else {
        return;
    };
    traits_get_dependencies(
        &TraitsGetDependenciesInputs {
            abc,
            abc_index,
            traits: &body.traits,
            script_index,
            class_index,
            is_static,
            custom_namespace: None,
            ignore_package,
        },
        &mut TraitsGetDependenciesOutputs {
            dependencies,
            uses,
            number_context,
        },
    );
    for exception in &body.exceptions {
        super::parse_dependencies_from_multiname(
            &super::ParseDependenciesFromMultinameInputs {
                abc_index,
                abc,
                script_index,
                class_index,
                multiname_index: i32::try_from(exception.type_name).unwrap_or(0),
                ignore_package,
                dependency_type: DependencyType::Expression,
            },
            &mut super::ParseDependenciesFromMultinameOutputs { dependencies, uses },
        );
    }

    if let Some(code) = decode(abc, method_u32) {
        super::scan::scan_instructions(
            &ScanInstructionsInputs {
                abc_index,
                abc,
                script_index,
                class_index,
                is_static,
                ignore_package,
                method_index,
                code: &code,
            },
            &mut ScanInstructionsOutputs {
                dependencies,
                uses,
                number_context,
                visited_methods,
            },
        );
    }
}
