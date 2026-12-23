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
    PromotePrep, PromoteWalk, PropOutcome, promote_prep, promote_prop, promote_set_slot,
};

/// Arguments for [`promote_trait_initializers_ir`].
pub struct PromoteTraitInitializersIrArgs<'a, S> {
    pub list: &'a mut Vec<Stmt>,
    pub constants: &'a Avm2ConstantPool,
    pub used_deobfuscations: &'a HashSet<String, S>,
    pub initializer_type: i32,
    pub method_index: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub abc: &'a Rc<Abc>,
    pub body: Option<&'a MethodBody>,
    pub fully_qualified_names: &'a [DottedChain],
    pub init_traits: &'a [Trait],
    pub init_trait_classes: &'a [i32],
    pub assigned: &'a mut Vec<(TraitKey, AssignedValueIr)>,
    pub script_local_initializers: &'a mut Vec<Stmt>,
    pub shared: &'a SharedContext,
    pub state: &'a RenderState,
}

/// Java promotion loop (`loopi:`) over IR statements.
pub fn promote_trait_initializers_ir<S: std::hash::BuildHasher + Clone>(
    args: PromoteTraitInitializersIrArgs<S>,
) {
    let prep = promote_prep(&args);
    let PromoteTraitInitializersIrArgs {
        list,
        constants,
        used_deobfuscations,
        initializer_type,
        method_index,
        is_static,
        class_index: _class_index,
        abc,
        body: _body,
        fully_qualified_names,
        init_traits,
        init_trait_classes: _init_trait_classes,
        assigned,
        script_local_initializers,
        shared,
        state,
    } = args;
    let PromotePrep {
        init_classes: init_class_names,
        activation: activation_names,
        uninitialized_inherited: uninitialized_inherited_names,
    } = prep;
    let mut walk = PromoteWalk {
        list,
        constants,
        used_deobfuscations,
        initializer_type,
        method_index,
        is_static,
        abc,
        fully_qualified_names,
        init_traits,
        assigned,
        script_local_initializers,
        shared,
        state,
        init_class_names,
        activation_names,
        uninitialized_inherited_names,
    };

    let mut i = 0usize;
    while i < walk.list.len() {
        if promote_set_slot(&mut walk, i) {
            i += 1;
            continue;
        }

        // InitProperty/SetProperty promotion.
        match promote_prop(&mut walk, i) {
            PropOutcome::Advance => {
                i += 1;
            }
            PropOutcome::BreakLoop => break,
            PropOutcome::Removed => {}
        }
    }
}
