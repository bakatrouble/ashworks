// SPDX-License-Identifier: LGPL-3.0-or-later
//! Instruction scan of
//! `DependencyParser.parseDependenciesFromMethodInfo`
//! (split of `method_info` for the layout
//! gate; see `super::method_info` module doc).

use crate::flash::exporters::script::dependency_parser::method_info::{
    ParseDependenciesFromMethodInfoInputs, ParseDependenciesFromMethodInfoOutputs,
};
use crate::flash::exporters::script::dependency_parser::namespace::{
    ParseDependenciesFromNsInputs, ParseDependenciesFromNsOutputs,
};
use crate::flash::exporters::script::dependency_parser::scan_types::{
    ParseCallPropertyReturnTypeInputs, ParseCallPropertyReturnTypeOutputs,
};
use crate::flash::exporters::script::dependency_parser::{
    ParseDependenciesFromMultinameMemberInputs, ParseDependenciesFromMultinameMemberOutputs,
};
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

/// Read-only inputs of [`scan_instructions`].
pub(super) struct ScanInstructionsInputs<'a> {
    pub abc_index: &'a AbcIndexing,
    pub abc: &'a Rc<Abc>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
    pub method_index: i32,
    pub code: &'a Avm2Code,
}

/// Mutable outputs of [`scan_instructions`].
pub(super) struct ScanInstructionsOutputs<'a> {
    pub dependencies: &'a mut Vec<Dependency>,
    pub uses: &'a mut NamespaceUses,
    pub number_context: &'a mut Option<i32>,
    pub visited_methods: &'a mut Vec<i32>,
}

/// Instruction scan (Java loop body of
/// `parseDependenciesFromMethodInfo`).
pub(super) fn scan_instructions(
    inputs: &ScanInstructionsInputs<'_>,
    outputs: &mut ScanInstructionsOutputs<'_>,
) {
    let abc_index = inputs.abc_index;
    let abc = inputs.abc;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let is_static = inputs.is_static;
    let ignore_package = inputs.ignore_package;
    let method_index = inputs.method_index;
    let code = inputs.code;
    let dependencies = &mut *outputs.dependencies;
    let uses = &mut *outputs.uses;
    let number_context = &mut *outputs.number_context;
    let visited_methods = &mut *outputs.visited_methods;
    let instructions = &code.code;
    let last_new_class = instructions
        .iter()
        .rposition(|ins| ins.definition.code == op::NewClass)
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(-1));
    let has_new_class = last_new_class >= 0;
    let inputs = ScanWalkInputs {
        abc_index,
        abc,
        script_index,
        class_index,
        is_static,
        ignore_package,
        method_index,
        instructions,
    };
    let mut outputs = ScanWalkOutputs {
        dependencies,
        uses,
        number_context,
        visited_methods,
    };
    let mut was_new_class = false;
    let mut prev_index: Option<usize> = None;
    for index in 0..inputs.instructions.len() {
        if scan_instruction_head(
            &inputs,
            &mut outputs,
            last_new_class,
            has_new_class,
            &mut was_new_class,
            prev_index,
            index,
        ) {
            scan_operands(&inputs, &mut outputs, index);
            prev_index = Some(index);
        }
    }
}

/// Read-only inputs of [`scan_head_class_and_alchemy`].
struct ScanWalkInputs<'a> {
    abc_index: &'a AbcIndexing,
    abc: &'a Rc<Abc>,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    ignore_package: Option<&'a DottedChain>,
    method_index: i32,
    instructions: &'a [Avm2Instruction],
}

/// Mutable outputs of [`scan_head_class_and_alchemy`].
struct ScanWalkOutputs<'a> {
    dependencies: &'a mut Vec<Dependency>,
    uses: &'a mut NamespaceUses,
    number_context: &'a mut Option<i32>,
    visited_methods: &'a mut Vec<i32>,
}

/// Class-parent/alchemy head pre-checks of [`scan_instruction_head`].
fn scan_head_class_and_alchemy(
    last_new_class: i32,
    has_new_class: bool,
    was_new_class: &mut bool,
    inputs: &ScanWalkInputs<'_>,
    outputs: &mut ScanWalkOutputs<'_>,
    index: usize,
) -> bool {
    let ins_code = inputs.instructions[index].definition.code;
    // Do not parse outputs.dependencies from class
    // parent chain (Java `continue` also
    // skips the prevIns update).
    if inputs.class_index == -1 && has_new_class && !*was_new_class {
        if ins_code == op::NewClass {
            *was_new_class = true;
        }
        return true;
    }
    // Ignore class parents in script
    // initializer.
    if ins_code == op::GetLex && i32::try_from(index).unwrap_or(i32::MAX) < last_new_class {
        return true;
    }

    if is_alchemy_type(ins_code) {
        let nimport =
            alchemy_package().add_with_suffix(Some(inputs.instructions[index].definition.name));
        let dep_exp = Dependency::new(nimport, DependencyType::Expression);
        if !outputs.dependencies.contains(&dep_exp) {
            outputs.dependencies.push(dep_exp);
        }
    }
    false
}

/// Per-instruction head checks of [`scan_instructions`];
/// `false` skips the instruction (and its prev update).
fn scan_instruction_head(
    inputs: &ScanWalkInputs<'_>,
    outputs: &mut ScanWalkOutputs<'_>,
    last_new_class: i32,
    has_new_class: bool,
    was_new_class: &mut bool,
    prev_index: Option<usize>,
    index: usize,
) -> bool {
    let ins = &inputs.instructions[index];
    let ins_code = ins.definition.code;
    let next_code = inputs
        .instructions
        .get(index + 1)
        .map(|next| next.definition.code);

    if scan_head_class_and_alchemy(
        last_new_class,
        has_new_class,
        was_new_class,
        inputs,
        outputs,
        index,
    ) {
        return false;
    }
    if ins_code == op::NewFunction && next_code != Some(op::Pop) {
        let target = ins.operands.first().copied().unwrap_or(0);
        if target != inputs.method_index && !outputs.visited_methods.contains(&target) {
            parse_dependencies_from_method_info(
                &ParseDependenciesFromMethodInfoInputs {
                    abc_index: inputs.abc_index,
                    abc: inputs.abc,
                    script_index: inputs.script_index,
                    class_index: inputs.class_index,
                    is_static: inputs.is_static,
                    ignore_package: inputs.ignore_package,
                    method_index: target,
                },
                &mut ParseDependenciesFromMethodInfoOutputs {
                    dependencies: &mut *outputs.dependencies,
                    uses: &mut *outputs.uses,
                    number_context: &mut *outputs.number_context,
                    visited_methods: &mut *outputs.visited_methods,
                },
            );
        }
    }
    if ins_code == op::ConstructProp {
        let operand = ins.operands.first().copied().unwrap_or(0);
        let pool = Avm2ConstantPool::new(inputs.abc.clone());
        if is_multiname_l(&pool, operand) {
            outputs.dependencies.push(Dependency::new(
                DottedChain::parse_no_suffix(Some("flash.utils.getDefinitionByName")),
                DependencyType::Namespace,
            ));
        }
    }
    if ins_code == op::Construct
        && let Some(prev) = prev_index.and_then(|pos| inputs.instructions.get(pos))
        && prev.definition.code == op::GetProperty
    {
        let operand = prev.operands.first().copied().unwrap_or(0);
        let pool = Avm2ConstantPool::new(inputs.abc.clone());
        if is_multiname_l(&pool, operand) {
            outputs.dependencies.push(Dependency::new(
                DottedChain::parse_no_suffix(Some("flash.utils.getDefinitionByName")),
                DependencyType::Namespace,
            ));
        }
    }
    if ins_code == op::CallProperty
        && prev_index.is_some()
        && inputs.class_index > -1
        && is_followed_by_set_local(inputs.instructions, index)
    {
        let prev = prev_index.and_then(|pos| inputs.instructions.get(pos));
        if let Some(prev) = prev {
            parse_call_property_return_type(
                &ParseCallPropertyReturnTypeInputs {
                    abc_index: inputs.abc_index,
                    abc: inputs.abc,
                    script_index: inputs.script_index,
                    class_index: inputs.class_index,
                    ignore_package: inputs.ignore_package,
                    prev_ins: prev,
                    call_ins: ins,
                },
                &mut ParseCallPropertyReturnTypeOutputs {
                    dependencies: &mut *outputs.dependencies,
                    uses: &mut *outputs.uses,
                },
            );
        }
    }
    if inputs.class_index > -1 && ins_code == op::GetOuterScope {
        let depth = ins.operands.first().copied().unwrap_or(0);
        if depth > 0 {
            parse_outer_scope(
                inputs.abc_index,
                inputs.abc,
                inputs.script_index,
                inputs.class_index,
                &mut *outputs.dependencies,
                depth,
            );
        }
    }

    true
}

/// Operand scan of [`scan_instructions`].
fn scan_operands(inputs: &ScanWalkInputs<'_>, outputs: &mut ScanWalkOutputs<'_>, index: usize) {
    let ins = &inputs.instructions[index];
    let ins_code = ins.definition.code;
    let pool = Avm2ConstantPool::new(inputs.abc.clone());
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
                    inputs.abc_index.find_lexical_package_property(
                        inputs.abc,
                        inputs.script_index,
                        operand,
                    )
                } else {
                    None
                };
                if let Some(package_property) = package_property {
                    let dependency = Dependency::new(package_property, DependencyType::Expression);
                    if !outputs.dependencies.contains(&dependency) {
                        outputs.dependencies.push(dependency);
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
                        &ParseDependenciesFromMultinameMemberInputs {
                            abc_index: inputs.abc_index,
                            abc: inputs.abc,
                            script_index: inputs.script_index,
                            class_index: inputs.class_index,
                            multiname_index: operand,
                            ignore_package: inputs.ignore_package,
                            dependency_type: DependencyType::Expression,
                            member_access,
                        },
                        &mut ParseDependenciesFromMultinameMemberOutputs {
                            dependencies: &mut *outputs.dependencies,
                            uses: &mut *outputs.uses,
                        },
                    );
                }
            }
        }
        if outputs.uses.collect_undeclared
            && *operand_kind == DAT_NAMESPACE_INDEX
            && operand > 0
            && operand < pool.get_namespace_count()
        {
            parse_dependencies_from_ns(
                DependencyType::Namespace,
                false,
                false,
                &ParseDependenciesFromNsInputs {
                    abc_index: inputs.abc_index,
                    abc: inputs.abc,
                    script_index: inputs.script_index,
                    class_index: inputs.class_index,
                    namespace_index: operand,
                    ignore_package: inputs.ignore_package,
                    name: "",
                    namespace_suffix: "",
                },
                &mut ParseDependenciesFromNsOutputs {
                    dependencies: &mut *outputs.dependencies,
                    uses: &mut *outputs.uses,
                },
            );
        }
        if *operand_kind == DAT_NUMBER_CONTEXT {
            *outputs.number_context = Some(operand);
        }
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
