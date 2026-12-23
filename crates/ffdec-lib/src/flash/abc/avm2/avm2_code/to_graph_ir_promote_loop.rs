// SPDX-License-Identifier: LGPL-3.0-or-later
//! Main promotion loop for the IR trait-initializer
//! promotion (`to_graph_ir_promote.rs` helpers,
//! `to_graph_ir_promote_scan.rs` scans).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::ir::Stmt;

use super::to_graph_ir_promote_loop_helpers::{
    PromotePrep, PromoteWalkInputs, PromoteWalkOutputs, PropOutcome, promote_prep, promote_prop,
    promote_set_slot,
};

/// Read-only inputs of [`promote_trait_initializers_ir`].
pub struct PromoteTraitInitializersIrInputs<'a, S> {
    pub constants: &'a Avm2ConstantPool,
    pub used_deobfuscations: &'a HashSet<String, S>,
    pub initializer_type: i32,
    pub method_index: i32,
    pub is_static: bool,
    pub abc: &'a Rc<Abc>,
    pub fully_qualified_names: &'a [DottedChain],
    pub init_traits: &'a [Trait],
}

/// Mutable outputs of [`promote_trait_initializers_ir`].
pub struct PromoteTraitInitializersIrOutputs<'a> {
    pub list: &'a mut Vec<Stmt>,
    pub assigned: &'a mut Vec<(TraitKey, AssignedValueIr)>,
    pub script_local_initializers: &'a mut Vec<Stmt>,
}

/// Java promotion loop (`loopi:`) over IR statements.
pub fn promote_trait_initializers_ir<S: std::hash::BuildHasher + Clone>(
    shared: &SharedContext,
    state: &RenderState,
    class_index: i32,
    body: Option<&MethodBody>,
    init_trait_classes: &[i32],
    inputs: &PromoteTraitInitializersIrInputs<'_, S>,
    outputs: &mut PromoteTraitInitializersIrOutputs<'_>,
) {
    let prep = promote_prep(class_index, body, init_trait_classes, inputs, outputs);
    let constants = inputs.constants;
    let used_deobfuscations = inputs.used_deobfuscations;
    let initializer_type = inputs.initializer_type;
    let method_index = inputs.method_index;
    let is_static = inputs.is_static;
    let abc = inputs.abc;
    let fully_qualified_names = inputs.fully_qualified_names;
    let init_traits = inputs.init_traits;
    let list = &mut *outputs.list;
    let assigned = &mut *outputs.assigned;
    let script_local_initializers = &mut *outputs.script_local_initializers;
    let PromotePrep {
        init_classes: init_class_names,
        activation: activation_names,
        uninitialized_inherited: uninitialized_inherited_names,
    } = prep;
    let walk_inputs = PromoteWalkInputs {
        constants,
        used_deobfuscations,
        initializer_type,
        method_index,
        is_static,
        abc,
        fully_qualified_names,
        init_traits,
    };
    let mut walk_outputs = PromoteWalkOutputs {
        list,
        assigned,
        script_local_initializers,
        init_class_names,
        activation_names,
        uninitialized_inherited_names,
    };

    let mut i = 0usize;
    while i < walk_outputs.list.len() {
        if promote_set_slot(shared, state, &walk_inputs, &mut walk_outputs, i) {
            i += 1;
            continue;
        }

        // InitProperty/SetProperty promotion.
        match promote_prop(shared, state, &walk_inputs, &mut walk_outputs, i) {
            PropOutcome::Advance => {
                i += 1;
            }
            PropOutcome::BreakLoop => break,
            PropOutcome::Removed => {}
        }
    }
}
