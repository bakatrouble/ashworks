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

use crate::flash::abc::types::traits::trait_convert::dependencies::TraitsGetDependenciesArgs;
use crate::flash::exporters::script::dependency_parser::scan::ScanInstructionsArgs;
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

fn find_body(abc: &Abc, method_index: u32) -> Option<&ash_abc_core::structured::MethodBody> {
    abc.bodies.iter().find(|body| body.method == method_index)
}

fn decode(abc: &Rc<Abc>, method_index: u32) -> Option<Avm2Code> {
    let body = find_body(abc, method_index)?;
    Some(Avm2Code::from_code_bytes(&body.code, Some(body)))
}

/// Arguments for [`parse_dependencies_from_new_functions`].
pub struct ParseDependenciesFromNewFunctionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub method_index: i32,
    pub uses: &'a5 mut NamespaceUses,
    pub number_context: &'a6 mut Option<i32>,
}

/// Dependencies from nested newfunction bodies
/// (Java `parseDependenciesFromNewFunctionsInMethodInfo`).
pub fn parse_dependencies_from_new_functions(
    args: ParseDependenciesFromNewFunctionsArgs<'_, '_, '_, '_, '_, '_>,
) {
    let ParseDependenciesFromNewFunctionsArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        dependencies,
        ignore_package,
        method_index,
        uses,
        number_context,
    } = args;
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
                parse_dependencies_from_method_info(ParseDependenciesFromMethodInfoArgs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    is_static,
                    dependencies,
                    ignore_package,
                    method_index: target,
                    uses,
                    number_context,
                    visited_methods: &mut visited,
                });
            }
        }
    }
}

/// Arguments for [`parse_dependencies_from_method_info`].
pub struct ParseDependenciesFromMethodInfoArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub abc_index: &'a1 AbcIndexing,
    pub abc: &'a2 Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub dependencies: &'a3 mut Vec<Dependency>,
    pub ignore_package: Option<&'a4 DottedChain>,
    pub method_index: i32,
    pub uses: &'a5 mut NamespaceUses,
    pub number_context: &'a6 mut Option<i32>,
    pub visited_methods: &'a7 mut Vec<i32>,
}

/// Dependencies from a method signature and
/// body (Java `parseDependenciesFromMethodInfo`).
pub fn parse_dependencies_from_method_info(
    args: ParseDependenciesFromMethodInfoArgs<'_, '_, '_, '_, '_, '_, '_>,
) {
    let ParseDependenciesFromMethodInfoArgs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        dependencies,
        ignore_package,
        method_index,
        uses,
        number_context,
        visited_methods,
    } = args;
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    else {
        return;
    };
    let method = method.clone();
    visited_methods.push(method_index);
    if method.return_type != 0 {
        super::parse_dependencies_from_multiname(super::ParseDependenciesFromMultinameArgs {
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            multiname_index: i32::try_from(method.return_type).unwrap_or(0),
            ignore_package,
            dependency_type: DependencyType::Signature,
            uses,
        });
    }
    for param in &method.params {
        if *param != 0 {
            super::parse_dependencies_from_multiname(super::ParseDependenciesFromMultinameArgs {
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                multiname_index: i32::try_from(*param).unwrap_or(0),
                ignore_package,
                dependency_type: DependencyType::Signature,
                uses,
            });
        }
    }

    let method_u32 = u32::try_from(method_index).unwrap_or(0);
    let Some(body) = find_body(abc, method_u32).cloned() else {
        return;
    };
    traits_get_dependencies(TraitsGetDependenciesArgs {
        abc,
        abc_index,
        traits: &body.traits,
        script_index,
        class_index,
        is_static,
        custom_namespace: None,
        dependencies,
        ignore_package,
        uses,
        number_context,
    });
    for exception in &body.exceptions {
        super::parse_dependencies_from_multiname(super::ParseDependenciesFromMultinameArgs {
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            multiname_index: i32::try_from(exception.type_name).unwrap_or(0),
            ignore_package,
            dependency_type: DependencyType::Expression,
            uses,
        });
    }

    if let Some(code) = decode(abc, method_u32) {
        super::scan::scan_instructions(ScanInstructionsArgs {
            abc_index,
            abc,
            script_index,
            class_index,
            is_static,
            dependencies,
            ignore_package,
            method_index,
            uses,
            number_context,
            visited_methods,
            code: &code,
        });
    }
}
