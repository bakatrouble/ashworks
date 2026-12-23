// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-body rendering wrappers split from `to_source` (layout
//! gate; no behavior change).

use crate::flash::abc::types::method_body::source::MethodBodySourceFullInputs;
use crate::flash::abc::types::method_body::to_source::{
    ConvertMethodBodyItemsInputs, ConvertMethodBodyItemsOutputs,
};
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::hook_install::install_convert_hooks;

use super::to_source::convert_method_body_items;
use crate::ir::lower::indent_lines;

/// Decompiles one method body to AS3 source
/// text (Java `MethodBody.toSource` with its
/// `convert` + `toString` sequence; the
/// three-level indent of the Java writer is
/// preserved).
#[must_use]
pub fn decompile_method_to_as3(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: &[Rc<MethodBody>],
) -> String {
    to_source_method_body_with_heuristic(&ToSourceMethodBodyWithHeuristicInputs {
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        call_stack,
        heuristic_local_names: false,
    })
}

/// Arguments for [`to_source_method_body_with_heuristic`].
pub struct ToSourceMethodBodyWithHeuristicInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub body: &'a MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: &'a [Rc<MethodBody>],
    pub heuristic_local_names: bool,
}

/// [`to_source_method_body`] with optional
///  heuristic local naming (port
/// extension; `false` is byte-identical).
#[must_use]
pub fn to_source_method_body_with_heuristic(
    args: &ToSourceMethodBodyWithHeuristicInputs,
) -> String {
    let ToSourceMethodBodyWithHeuristicInputs {
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        call_stack,
        heuristic_local_names,
    } = *args;
    let mut convert_data = ConvertData::new();
    install_convert_hooks(&mut convert_data);
    convert_data.heuristic_local_names = heuristic_local_names;
    convert_data.deobfuscation_mode = 0;
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let used_deobfuscations: HashSet<String> = HashSet::new();
    let items = convert_method_body_items(
        &[],
        false,
        0,
        Some(Vec::new()),
        &used_deobfuscations,
        &ConvertMethodBodyItemsInputs {
            abc,
            abc_index,
            body,
            swf_version,
            script_index,
            class_index,
            call_stack: call_stack.to_vec(),
            path: "",
        },
        &mut ConvertMethodBodyItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods,
        },
    );
    let source = super::source::method_body_source_full(
        &seen_methods,
        &used_deobfuscations,
        heuristic_local_names,
        0,
        &MethodBodySourceFullInputs {
            abc,
            body,
            converted: &items,
            swf_version,
            script_index,
            class_index,
            call_stack: call_stack.to_vec(),
            fully_qualified_names: &[],
            trait_convert_hooks: convert_data.trait_convert_hooks.clone(),
        },
    );
    indent_lines(&source, 3)
}
