// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-body rendering wrappers split from `to_source` (layout
//! gate; no behavior change).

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
    to_source_method_body_with_heuristic(
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        call_stack,
        false,
    )
}

/// [`to_source_method_body`] with optional
///  heuristic local naming (port
/// extension; `false` is byte-identical).
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn to_source_method_body_with_heuristic(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    body: &MethodBody,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: &[Rc<MethodBody>],
    heuristic_local_names: bool,
) -> String {
    let mut convert_data = ConvertData::new();
    convert_data.heuristic_local_names = heuristic_local_names;
    convert_data.deobfuscation_mode = 0;
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let used_deobfuscations: HashSet<String> = HashSet::new();
    let items = convert_method_body_items(
        abc,
        abc_index,
        body,
        swf_version,
        script_index,
        class_index,
        &mut convert_data,
        call_stack.to_vec(),
        "",
        &[],
        false,
        0,
        Some(Vec::new()),
        &mut seen_methods,
        &used_deobfuscations,
    );
    let source = super::source::method_body_source_full(
        abc,
        body,
        &items,
        swf_version,
        script_index,
        class_index,
        call_stack.to_vec(),
        &[],
        &seen_methods,
        &used_deobfuscations,
        heuristic_local_names,
        0,
    );
    indent_lines(&source, 3)
}
