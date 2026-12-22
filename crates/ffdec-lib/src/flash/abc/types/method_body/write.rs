// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-body rendering wrappers split from `to_source` (layout
//! gate; no behavior change).

use crate::flash::abc::types::method_body::source::MethodBodySourceFullArgs;
use crate::flash::abc::types::method_body::to_source::ConvertMethodBodyItemsArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;

use super::to_source::convert_method_body_items;
use crate::ir::lower::indent_lines;

/// Decompiles one method body to AS3 source
/// text (Java `MethodBody.toSource` with its
/// `convert` + `toString` sequence; the
/// three-level indent of the Java writer is
/// preserved).
#[must_use]
pub fn to_source_method_body(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: &[Rc<MethodBody>],
) -> String {
    to_source_method_body_with_heuristic(&ToSourceMethodBodyWithHeuristicArgs {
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
pub struct ToSourceMethodBodyWithHeuristicArgs<'a1, 'a2, 'a3, 'a4> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub body: &'a3 MethodBody,
    pub swf_version: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub call_stack: &'a4 [Rc<MethodBody>],
    pub heuristic_local_names: bool,
}

/// [`to_source_method_body`] with optional
///  heuristic local naming (port
/// extension; `false` is byte-identical).
#[must_use]
pub fn to_source_method_body_with_heuristic(
    args: &ToSourceMethodBodyWithHeuristicArgs<'_, '_, '_, '_>,
) -> String {
    let ToSourceMethodBodyWithHeuristicArgs {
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
    convert_data.heuristic_local_names = heuristic_local_names;
    convert_data.deobfuscation_mode = 0;
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let used_deobfuscations: HashSet<String> = HashSet::new();
    let items = convert_method_body_items(ConvertMethodBodyItemsArgs {
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        convert_data: &mut convert_data,
        call_stack: call_stack.to_vec(),
        path: "",
        fully_qualified_names: &[],
        is_static: false,
        initializer_type: 0,
        init_traits: Some(Vec::new()),
        seen_methods: &mut seen_methods,
        used_deobfuscations: &used_deobfuscations,
    });
    let source = super::source::method_body_source_full(MethodBodySourceFullArgs {
        abc,
        body,
        converted: &items,
        swf_version,
        script_index,
        class_index,
        call_stack: call_stack.to_vec(),
        fully_qualified_names: &[],
        seen_methods: &seen_methods,
        used_deobfuscations: &used_deobfuscations,
        heuristic_local_names,
        deobfuscation_mode: 0,
    });
    indent_lines(&source, 3)
}
