// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundles for `to_graph_target_items`
//! (split out for the 400-line layout limit).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::scope_stack::ScopeStack;

/// Read-only inputs of
/// [`super::to_graph_target_items::Avm2Code::to_graph_target_items`].
pub struct ToGraphTargetItemsInputs<'a> {
    pub used_deobfuscations: HashSet<String>,
    pub swf_version: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub abc_index: Option<Rc<dyn std::any::Any>>,
    pub this_has_default_to_primitive: bool,
    pub path: &'a str,
    pub method_index: i32,
    pub is_static: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub abc: Rc<Abc>,
    pub body: Option<Rc<MethodBody>>,
    pub local_reg_names: HashMap<i32, String>,
    pub scope_stack: Rc<RefCell<ScopeStack>>,
    pub initializer_type: i32,
    pub fully_qualified_names: Vec<DottedChain>,
    pub init_traits: Option<Vec<Trait>>,
    pub static_operation: i32,
    pub local_reg_assignment_ips: Rc<RefCell<FastHashMap<i32, i32>>>,
    pub init_trait_classes: Vec<i32>,
}

/// Mutable outputs of
/// [`super::to_graph_target_items::Avm2Code::to_graph_target_items`].
pub struct ToGraphTargetItemsOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
    pub seen_methods: &'a mut HashSet<i32>,
}

/// Arguments for
/// [`super::to_graph_target_items::inject_ir_declarations`].
pub(super) struct InjectIrDeclarationsInputs<'a> {
    pub stmts: &'a mut Vec<crate::ir::Stmt>,
    pub abc: &'a Rc<Abc>,
    pub body: &'a MethodBody,
    pub method_index: i32,
    pub constants: &'a Avm2ConstantPool,
    pub used_deobfuscations: &'a HashSet<String>,
    pub local_reg_names: &'a HashMap<i32, String>,
    pub reg_count: i32,
}
