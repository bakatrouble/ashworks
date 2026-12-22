// SPDX-License-Identifier: LGPL-3.0-or-later
//! Instruction scan of
//! `DependencyParser.parseDependenciesFromMethodInfo`
//! (split of `method_info` for the layout
//! gate; see `super::method_info` module doc).

use crate::flash::exporters::script::dependency_parser::ParseDependenciesFromMultinameMemberArgs;
use crate::flash::exporters::script::dependency_parser::method_info::ParseDependenciesFromMethodInfoArgs;
use crate::flash::exporters::script::dependency_parser::namespace::ParseDependenciesFromNsArgs;
use crate::flash::exporters::script::dependency_parser::scan_types::ParseCallPropertyReturnTypeArgs;
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname as PoolMultiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_code::Avm2Code;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instructions as op;
use crate::flash::abc::avm2::instructions::generated::definition_table::{
    DAT_MULTINAME_INDEX, DAT_NAMESPACE_INDEX, DAT_NUMBER_CONTEXT,
};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::dependency_type::DependencyType;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

use super::method_info::parse_dependencies_from_method_info;
use super::namespace::parse_dependencies_from_ns;
use super::parse_dependencies_from_multiname_member;
use super::scan_types::{parse_call_property_return_type, parse_outer_scope};
use crate::flash::abc::avm2::instructions::alchemy_type_ins::alchemy_package;
use crate::flash::abc::avm2::instructions::alchemy_type_ins::is_alchemy_type;
use crate::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;

fn is_multiname_l(pool: &Avm2ConstantPool, index: i32) -> bool {
    matches!(
        pool.get_multiname(index),
        Some(PoolMultiname::MultinameL { .. } | PoolMultiname::MultinameLA { .. })
    )
}

/// Arguments for [`scan_instructions`].
pub(super) struct ScanInstructionsArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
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
    pub code: &'a8 Avm2Code,
}

/// Instruction scan (Java loop body of
/// `parseDependenciesFromMethodInfo`).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(super) fn scan_instructions(args: ScanInstructionsArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
    let ScanInstructionsArgs {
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
        code,
    } = args;
    let instructions = &code.code;
    let last_new_class = instructions
        .iter()
        .rposition(|ins| ins.definition.code == op::NewClass)
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(-1));
    let has_new_class = last_new_class >= 0;
    let mut was_new_class = false;
    let mut prev_index: Option<usize> = None;
    for index in 0..instructions.len() {
        let ins = &instructions[index];
        let ins_code = ins.definition.code;
        let next_code = instructions.get(index + 1).map(|next| next.definition.code);

        // Do not parse dependencies from class
        // parent chain (Java `continue` also
        // skips the prevIns update).
        if class_index == -1 && has_new_class && !was_new_class {
            if ins_code == op::NewClass {
                was_new_class = true;
            }
            continue;
        }
        // Ignore class parents in script
        // initializer.
        if ins_code == op::GetLex && i32::try_from(index).unwrap_or(i32::MAX) < last_new_class {
            continue;
        }

        if is_alchemy_type(ins_code) {
            let nimport = alchemy_package().add_with_suffix(Some(ins.definition.name));
            let dep_exp = Dependency::new(nimport, DependencyType::Expression);
            if !dependencies.contains(&dep_exp) {
                dependencies.push(dep_exp);
            }
        }
        if ins_code == op::NewFunction && next_code != Some(op::Pop) {
            let target = ins.operands.first().copied().unwrap_or(0);
            if target != method_index && !visited_methods.contains(&target) {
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
                    visited_methods,
                });
            }
        }
        if ins_code == op::ConstructProp {
            let operand = ins.operands.first().copied().unwrap_or(0);
            let pool = Avm2ConstantPool::new(abc.clone());
            if is_multiname_l(&pool, operand) {
                dependencies.push(Dependency::new(
                    DottedChain::parse_no_suffix(Some("flash.utils.getDefinitionByName")),
                    DependencyType::Namespace,
                ));
            }
        }
        if ins_code == op::Construct
            && let Some(prev) = prev_index.and_then(|pos| instructions.get(pos))
            && prev.definition.code == op::GetProperty
        {
            let operand = prev.operands.first().copied().unwrap_or(0);
            let pool = Avm2ConstantPool::new(abc.clone());
            if is_multiname_l(&pool, operand) {
                dependencies.push(Dependency::new(
                    DottedChain::parse_no_suffix(Some("flash.utils.getDefinitionByName")),
                    DependencyType::Namespace,
                ));
            }
        }
        if ins_code == op::CallProperty
            && prev_index.is_some()
            && class_index > -1
            && is_followed_by_set_local(instructions, index)
        {
            let prev = prev_index.and_then(|pos| instructions.get(pos));
            if let Some(prev) = prev {
                parse_call_property_return_type(ParseCallPropertyReturnTypeArgs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    dependencies,
                    ignore_package,
                    uses,
                    prev_ins: prev,
                    call_ins: ins,
                });
            }
        }
        if class_index > -1 && ins_code == op::GetOuterScope {
            let depth = ins.operands.first().copied().unwrap_or(0);
            if depth > 0 {
                parse_outer_scope(
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    dependencies,
                    depth,
                );
            }
        }

        let pool = Avm2ConstantPool::new(abc.clone());
        for (operand_pos, operand_kind) in ins.definition.operands.iter().enumerate() {
            let operand = ins.operands.get(operand_pos).copied().unwrap_or(0);
            if *operand_kind == DAT_MULTINAME_INDEX {
                let count = pool.get_multiname_count();
                if operand > 0 && operand < count {
                    let lexical_lookup = matches!(
                        ins_code,
                        op::GetLex | op::FindProperty | op::FindPropertyStrict | op::ConstructProp
                    );
                    let package_property = if lexical_lookup {
                        abc_index.find_lexical_package_property(abc, script_index, operand)
                    } else {
                        None
                    };
                    if let Some(package_property) = package_property {
                        let dependency =
                            Dependency::new(package_property, DependencyType::Expression);
                        if !dependencies.contains(&dependency) {
                            dependencies.push(dependency);
                        }
                    } else {
                        let member_access = matches!(
                            ins_code,
                            op::CallProperty
                                | op::CallPropVoid
                                | op::GetProperty
                                | op::SetProperty
                                | op::ConstructProp
                        );
                        parse_dependencies_from_multiname_member(
                            ParseDependenciesFromMultinameMemberArgs {
                                abc_index,
                                abc,
                                script_index,
                                class_index,
                                dependencies,
                                multiname_index: operand,
                                ignore_package,
                                dependency_type: DependencyType::Expression,
                                uses,
                                member_access,
                            },
                        );
                    }
                }
            }
            if uses.collect_undeclared
                && *operand_kind == DAT_NAMESPACE_INDEX
                && operand > 0
                && operand < pool.get_namespace_count()
            {
                parse_dependencies_from_ns(ParseDependenciesFromNsArgs {
                    abc_index,
                    abc,
                    script_index,
                    class_index,
                    dependencies,
                    namespace_index: operand,
                    ignore_package,
                    name: "",
                    namespace_suffix: "",
                    dependency_type: DependencyType::Namespace,
                    uses,
                    open_namespace: false,
                    member_access: false,
                });
            }
            if *operand_kind == DAT_NUMBER_CONTEXT {
                *number_context = Some(operand);
            }
        }
        prev_index = Some(index);
    }
}

fn is_followed_by_set_local(instructions: &[Avm2Instruction], call_index: usize) -> bool {
    for ins in instructions.iter().skip(call_index + 1) {
        match ins.definition.code {
            code if code == op::DebugLine || code == op::DebugFile || code == op::Debug => {}
            code => {
                return matches!(
                    code,
                    op::SetLocal | op::SetLocal0 | op::SetLocal1 | op::SetLocal2 | op::SetLocal3
                );
            }
        }
    }
    false
}
