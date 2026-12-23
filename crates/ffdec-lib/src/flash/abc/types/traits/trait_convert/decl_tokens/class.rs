// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class/interface declaration conversion to IR
//! (Java `TraitClass.toString`).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::class_trait::TraitKindFilter;
use crate::graph::dotted_chain::DottedChain;
use crate::ir::Stmt;

use super::super::namespaces::GeneratedNamespaces;
use super::class_decl::{ClassTraitStmtInputs, class_trait_stmt};
use super::method::{
    FunctionTraitStmtInputs, FunctionTraitStmtOutputs, MethodTraitStmtInputs,
    MethodTraitStmtOutputs, function_trait_stmt, method_trait_stmt,
};

fn kind_matches(filter: &[TraitKindFilter], trait_: &Trait) -> bool {
    if filter.is_empty() {
        return true;
    }
    filter.iter().any(|kind| match kind {
        TraitKindFilter::SlotConst => trait_.tag() == 0 || trait_.tag() == 6,
        TraitKindFilter::MethodGetterSetter => (1..=3).contains(&trait_.tag()),
        TraitKindFilter::Function => trait_.tag() == 5,
        TraitKindFilter::Class => trait_.tag() == 4,
    })
}

pub(super) fn plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}

/// Slot/const trait statement from the convert-data
/// assigned snapshot (value-kind constants carry no IR
/// value; the printer resolves them from the trait).
fn slot_const_stmt(
    trait_: &Trait,
    convert_data: &ConvertData,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    trait_index: i32,
    fully_qualified_names: &[DottedChain],
) -> Stmt {
    let assigned = convert_data.assigned_value(&TraitKey::of(trait_));
    Stmt::TraitSlotConst {
        trait_: trait_.clone(),
        value: assigned.map(|a| a.value.clone()),
        is_static,
        script_index,
        class_index,
        initializer: assigned.map_or(0, |a| a.initializer),
        method_index: assigned.map_or(0, |a| a.method),
        trait_index,
        fqn_snapshot: Some(Rc::new(fully_qualified_names.to_vec())),
    }
}

/// Read-only inputs of [`trait_decl_stmt`].
pub struct TraitDeclStmtInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub swf_version: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub script_index: i32,
    pub inside_interface: bool,
}

/// Mutable outputs of [`trait_decl_stmt`].
pub struct TraitDeclStmtOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
    pub generated: &'a mut GeneratedNamespaces,
}

/// Per-trait declaration statement dispatch.
#[must_use]
pub fn trait_decl_stmt(
    fully_qualified_names: &[DottedChain],
    inputs: &TraitDeclStmtInputs<'_>,
    outputs: &mut TraitDeclStmtOutputs<'_>,
) -> Vec<Stmt> {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let trait_ = inputs.trait_;
    let swf_version = inputs.swf_version;
    let is_static = inputs.is_static;
    let class_index = inputs.class_index;
    let script_index = inputs.script_index;
    let inside_interface = inputs.inside_interface;
    let convert_data = &mut *outputs.convert_data;
    let generated = &mut *outputs.generated;
    match trait_.tag() {
        0 | 6 => vec![slot_const_stmt(
            trait_,
            convert_data,
            is_static,
            class_index,
            script_index,
            0,
            fully_qualified_names,
        )],
        1..=3 => vec![method_trait_stmt(
            fully_qualified_names,
            &MethodTraitStmtInputs {
                abc,
                abc_index,
                trait_,
                swf_version,
                is_static,
                class_index,
                script_index,
                inside_interface,
            },
            &mut MethodTraitStmtOutputs {
                convert_data,
                generated,
            },
        )],
        5 => vec![function_trait_stmt(
            fully_qualified_names,
            &FunctionTraitStmtInputs {
                abc,
                abc_index,
                trait_,
                swf_version,
                is_static,
                class_index,
                script_index,
                inside_interface,
            },
            &mut FunctionTraitStmtOutputs {
                convert_data,
                generated,
            },
        )],
        4 => vec![class_trait_stmt(ClassTraitStmtInputs {
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            script_index,
            fully_qualified_names,
            generated,
        })],
        _ => Vec::new(),
    }
}

/// Read-only inputs of [`traits_stmts`].
pub struct TraitsStmtsInputs<'a> {
    pub traits: &'a [Trait],
    pub filter: &'a [TraitKindFilter],
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub swf_version: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub script_index: i32,
}

/// Mutable outputs of [`traits_stmts`].
pub struct TraitsStmtsOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
    pub generated: &'a mut GeneratedNamespaces,
}

/// Filtered trait list statements (Java `Traits.toString`).
#[must_use]
pub fn traits_stmts(
    inside_interface: bool,
    ignored_trait_names: &[String],
    fully_qualified_names: &[DottedChain],
    inputs: &TraitsStmtsInputs<'_>,
    outputs: &mut TraitsStmtsOutputs<'_>,
) -> Vec<Stmt> {
    let traits = inputs.traits;
    let filter = inputs.filter;
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let swf_version = inputs.swf_version;
    let is_static = inputs.is_static;
    let class_index = inputs.class_index;
    let script_index = inputs.script_index;
    let convert_data = &mut *outputs.convert_data;
    let generated = &mut *outputs.generated;
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut out = Vec::new();
    for (index, trait_) in traits.iter().enumerate() {
        if !kind_matches(filter, trait_) {
            continue;
        }
        if ignored_trait_names.contains(&plain_name(&pool, trait_)) {
            continue;
        }
        let is_slot_const = trait_.tag() == 0 || trait_.tag() == 6;
        if is_slot_const && is_static && convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if is_slot_const {
            out.push(slot_const_stmt(
                trait_,
                convert_data,
                is_static,
                class_index,
                script_index,
                i32::try_from(index).unwrap_or(0),
                fully_qualified_names,
            ));
        } else {
            out.extend(trait_decl_stmt(
                fully_qualified_names,
                &TraitDeclStmtInputs {
                    abc,
                    abc_index,
                    trait_,
                    swf_version,
                    is_static,
                    class_index,
                    script_index,
                    inside_interface,
                },
                &mut TraitDeclStmtOutputs {
                    convert_data,
                    generated,
                },
            ));
        }
    }
    out
}
