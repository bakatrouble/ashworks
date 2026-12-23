// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `MethodBody.toSource` + `convert`/`toString`
//! AS branch over in-tree `ash_abc_core::structured::MethodBody`.
//!
//! Documented deviations:
//! - ASM export modes (`exportMode != AS`) are deferred to the
//!   ASM pipeline slice; this entry is AS-only like Java.
//! - Java prints converted items twice (NulWriter pass, then
//!   the real writer); the port prints once into the real writer.
//! - Deobfuscation follows `ConvertData.deobfuscationMode`
//!   (default 0 = PushFalseIfFalse only, see `super`
//!   doc); `Configuration.decompile` skip/timeout not ported.
//! - A fresh `ScopeStack` per conversion (Java threads caller's).
//! - Java returns `null` on interruption; port panics (sample probe).

use crate::graph::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::dotted_chain::DottedChain;
use crate::graph::abc_indexing::AbcIndexing;
use crate::graph::convert_data::ConvertData;
use crate::graph::deobfuscation_level::DeobfuscationLevel;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::scope_stack::ScopeStack;

/// Read-only inputs of [`convert_method_body_items`].
pub struct ConvertMethodBodyItemsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub body: &'a MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub path: &'a str,
}

/// Mutable outputs of [`convert_method_body_items`].
pub struct ConvertMethodBodyItemsOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
    pub seen_methods: &'a mut HashSet<i32>,
}

/// Converts a method body to graph items (Java
/// `MethodBody.convert` AS branch core).
#[must_use]
pub fn convert_method_body_items<S: BuildHasher>(
    fully_qualified_names: &[DottedChain],
    is_static: bool,
    initializer_type: i32,
    init_traits: Option<Vec<ash_abc_core::structured::Trait>>,
    used_deobfuscations: &HashSet<String, S>,
    inputs: &ConvertMethodBodyItemsInputs<'_>,
    outputs: &mut ConvertMethodBodyItemsOutputs<'_>,
) -> crate::ir::Body {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let body = inputs.body;
    let swf_version = inputs.swf_version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let call_stack = inputs.call_stack.clone();
    let path = inputs.path;
    let convert_data = &mut *outputs.convert_data;
    let seen_methods = &mut *outputs.seen_methods;
    convert_method_body_items_with_names(
        fully_qualified_names,
        is_static,
        initializer_type,
        init_traits,
        used_deobfuscations,
        &ConvertMethodBodyItemsWithNamesInputs {
            abc,
            abc_index,
            body,
            swf_version,
            script_index,
            class_index,
            call_stack,
            path,
        },
        &mut ConvertMethodBodyItemsWithNamesOutputs {
            convert_data,
            seen_methods,
        },
    )
    .0
}

/// Read-only inputs of [`convert_method_body_items_with_names`].
pub struct ConvertMethodBodyItemsWithNamesInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub body: &'a MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: Vec<Rc<MethodBody>>,
    pub path: &'a str,
}

/// Mutable outputs of [`convert_method_body_items_with_names`].
pub struct ConvertMethodBodyItemsWithNamesOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
    pub seen_methods: &'a mut HashSet<i32>,
}

/// [`convert_method_body_items`] returning the local register
/// names computed during conversion for reuse when printing.
#[must_use]
pub fn convert_method_body_items_with_names<S: BuildHasher>(
    fully_qualified_names: &[DottedChain],
    is_static: bool,
    initializer_type: i32,
    init_traits: Option<Vec<ash_abc_core::structured::Trait>>,
    used_deobfuscations: &HashSet<String, S>,
    inputs: &ConvertMethodBodyItemsWithNamesInputs<'_>,
    outputs: &mut ConvertMethodBodyItemsWithNamesOutputs<'_>,
) -> (crate::ir::Body, HashMap<i32, String>) {
    let abc = inputs.abc;
    let abc_index = inputs.abc_index;
    let body = inputs.body;
    let swf_version = inputs.swf_version;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let call_stack = inputs.call_stack.clone();
    let path = inputs.path;
    let convert_data = &mut *outputs.convert_data;
    let seen_methods = &mut *outputs.seen_methods;
    seen_methods.insert(i32::try_from(body.method).unwrap_or(i32::MAX));
    // Java: `convertMethodBody(convertData.
    // deobfuscationMode != 0, ...)`
    // (MethodBody.java:481) with the trait
    // threaded; the port trait context is
    // unavailable here (`None` — the landed
    // removers consume no trait, only the
    // plugin fire does). Mode 0 (default)
    // keeps the PushFalseIfFalse-only path.
    let level = DeobfuscationLevel::by_level(convert_data.deobfuscation_mode);
    let (converted_body, mut code, warnings) =
        crate::flash::abc::types::method_body::convert_method_body(
            &crate::flash::abc::types::method_body::ConvertMethodBodyInputs {
                abc,
                body,
                path,
                level,
                script_index,
                class_index,
                is_static,
                trait_: None,
            },
        );
    let mut local_reg_names =
        crate::flash::abc::types::method_body::get_local_reg_names(abc, &converted_body, &code);
    if convert_data.heuristic_local_names {
        let extra = crate::flash::abc::types::method_body::heuristic_local_names(
            abc,
            &converted_body,
            &code,
            &local_reg_names,
        );
        local_reg_names.extend(extra);
    }
    let cached_local_reg_names = local_reg_names.clone();
    let mut body_ir = code.to_graph_target_items(
        &ToGraphTargetItemsInputs {
            used_deobfuscations: used_deobfuscations.iter().cloned().collect(),
            swf_version,
            call_stack,
            abc_index: Some(Rc::new(abc_index.clone()) as Rc<dyn std::any::Any>),
            this_has_default_to_primitive: convert_data.this_has_default_to_primitive,
            path,
            method_index: i32::try_from(body.method).unwrap_or(i32::MAX),
            is_static,
            script_index,
            class_index,
            abc: abc.clone(),
            body: Some(Rc::new(converted_body.clone())),
            local_reg_names,
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            initializer_type,
            fully_qualified_names: fully_qualified_names.to_vec(),
            init_traits,
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            init_trait_classes: Vec::new(),
        },
        &mut ToGraphTargetItemsOutputs {
            convert_data,
            seen_methods,
        },
    );
    convert_data.remove_ignored_method_calls(abc, class_index, &mut body_ir.stmts);
    if let Some(filter) = &convert_data.restored_statement_filter {
        filter(body, &mut body_ir.stmts);
    }
    for warning in warnings.iter().rev() {
        body_ir.stmts.insert(
            0,
            crate::graph::ir::Stmt::Comment(Rc::from(warning.clone())),
        );
    }
    (body_ir, cached_local_reg_names)
}
