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

/// Dependencies from nested newfunction bodies
/// (Java `parseDependenciesFromNewFunctionsInMethodInfo`).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn parse_dependencies_from_new_functions(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    method_index: i32,
    uses: &mut NamespaceUses,
    number_context: &mut Option<i32>,
) {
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
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    is_static,
                    dependencies,
                    ignore_package,
                    target,
                    uses,
                    number_context,
                    &mut visited,
                );
            }
        }
    }
}

/// Dependencies from a method signature and
/// body (Java `parseDependenciesFromMethodInfo`).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn parse_dependencies_from_method_info(
    abc_index: &AbcIndexing,
    abc: &Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    dependencies: &mut Vec<Dependency>,
    ignore_package: Option<&DottedChain>,
    method_index: i32,
    uses: &mut NamespaceUses,
    number_context: &mut Option<i32>,
    visited_methods: &mut Vec<i32>,
) {
    let Some(method) = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
    else {
        return;
    };
    let method = method.clone();
    visited_methods.push(method_index);
    if method.return_type != 0 {
        super::parse_dependencies_from_multiname(
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            i32::try_from(method.return_type).unwrap_or(0),
            ignore_package,
            DependencyType::Signature,
            uses,
        );
    }
    for param in &method.params {
        if *param != 0 {
            super::parse_dependencies_from_multiname(
                abc_index,
                abc,
                script_index,
                class_index,
                dependencies,
                i32::try_from(*param).unwrap_or(0),
                ignore_package,
                DependencyType::Signature,
                uses,
            );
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
        super::parse_dependencies_from_multiname(
            abc_index,
            abc,
            script_index,
            class_index,
            dependencies,
            i32::try_from(exception.type_name).unwrap_or(0),
            ignore_package,
            DependencyType::Expression,
            uses,
        );
    }

    if let Some(code) = decode(abc, method_u32) {
        super::scan::scan_instructions(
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
            &code,
        );
    }
}
