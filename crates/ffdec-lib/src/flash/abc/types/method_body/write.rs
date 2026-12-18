// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method-body rendering wrappers split from `to_source` (layout
//! gate; no behavior change).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;

use super::to_source::{convert_method_body_items, write_method_body_items_full};

/// Prints converted items (Java
/// `MethodBody.toString(writer)` AS branch) with
/// the shipped `_loc{reg}_` fallback.
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
) {
    write_method_body_items_with_heuristic(
        writer,
        abc,
        body,
        items,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        false,
    );
}

/// Prints converted items with optional
/// FLEX-251 heuristic local naming (port
/// extension; `false` is byte-identical to
/// [`write_method_body_items`]).
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java toString arity mirrors the upstream signature; Java Set params are the port HashSet"
)]
pub fn write_method_body_items_with_heuristic(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    body: &MethodBody,
    items: &[Box<dyn GraphTargetItem>],
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    call_stack: Vec<Rc<MethodBody>>,
    fully_qualified_names: &[DottedChain],
    seen_methods: &HashSet<i32>,
    used_deobfuscations: &HashSet<String>,
    heuristic_local_names: bool,
) {
    write_method_body_items_full(
        writer,
        abc,
        body,
        items,
        swf_version,
        script_index,
        class_index,
        call_stack,
        fully_qualified_names,
        seen_methods,
        used_deobfuscations,
        heuristic_local_names,
        0,
    );
}

/// Decompiles one method body to AS3 source
/// text (Java `MethodBody.toSource` with its
/// `convert` + `toString` sequence; the
/// three-level indent of the Java writer is
/// preserved).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Java toSource arity mirrors the upstream signature"
)]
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
/// FLEX-251 heuristic local naming (port
/// extension; `false` is byte-identical).
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "Java toSource arity mirrors the upstream signature"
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
    let mut writer = GraphTextWriter::new();
    writer.indent().indent().indent();
    write_method_body_items_with_heuristic(
        &mut writer,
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
    );
    writer.unindent().unindent().unindent();
    writer.to_string()
}
