// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `MethodBody.toSource` +
//! `MethodBody.toString(writer)` AS branch
//! over in-tree `abc::structured::MethodBody`.
//!
//! Documented deviations:
//! - ASM export modes (`exportMode != AS`) are
//!   deferred to the ASM pipeline slice; this
//!   entry is AS-only like Java `toSource`.
//! - Java prints the converted items twice
//!   (convert's `NulWriter` pass, then the real
//!   writer); the port prints once into the
//!   real writer.
//! - Deobfuscator branches of
//!   `convertMethodBody` are deferred (see
//!   `super` module doc); the
//!   `Configuration.decompile` skip and timeout
//!   paths are not ported.
//! - Java returns `null` on interruption; the
//!   port propagates panics like the SDT probe.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, MethodBody};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph::Graph;
use crate::graph::model::comment_item::CommentItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::scope_stack::ScopeStack;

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
) -> String {
    let mut convert_data = ConvertData::new();
    convert_data.deobfuscation_mode = 0;
    let mut seen_methods: HashSet<i32> = HashSet::new();
    seen_methods.insert(i32::try_from(body.method).unwrap_or(i32::MAX));

    let (converted_body, mut code, warnings) = super::convert_method_body(abc, body, "");
    let local_reg_names = super::get_local_reg_names(abc, &converted_body, &code);
    let mut items = code.to_graph_target_items(
        HashSet::new(),
        swf_version,
        Vec::new(),
        Some(Rc::new(abc_index.clone()) as Rc<dyn std::any::Any>),
        convert_data.this_has_default_to_primitive,
        &mut convert_data,
        "",
        i32::try_from(body.method).unwrap_or(i32::MAX),
        false,
        script_index,
        class_index,
        abc.clone(),
        Some(Rc::new(converted_body.clone())),
        local_reg_names.clone(),
        Rc::new(RefCell::new(ScopeStack::new(true))),
        0,
        Vec::new(),
        Some(Vec::new()),
        0,
        Rc::new(RefCell::new(HashMap::new())),
        Vec::new(),
    );
    convert_data.remove_ignored_method_calls(abc, class_index, &mut items);
    if let Some(filter) = &convert_data.restored_statement_filter {
        filter(body, &mut items);
    }
    for warning in warnings.iter().rev() {
        items.insert(0, Box::new(CommentItem::new(warning.clone())));
    }

    // fullyQualifiedNames minus this body's
    // trait names (Java `toString` adjustment;
    // empty here as in Java `toSource`).
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut fully_qualified_names: Vec<DottedChain> = Vec::new();
    for trait_ in &body.traits {
        let name = pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            &HashSet::new(),
            &[],
            false,
            true,
        );
        let chain = DottedChain::parse_with_suffix(Some(&name));
        fully_qualified_names.retain(|existing| *existing != chain);
    }

    let local_data = LocalData::create(
        Vec::new(),
        abc,
        local_reg_names,
        fully_qualified_names,
        seen_methods,
        swf_version,
        HashSet::new(),
        class_index,
        script_index,
    );
    let mut writer = GraphTextWriter::new();
    writer.indent().indent().indent();
    Graph::graph_to_string(&items, &mut writer, &local_data);
    writer.unindent().unindent().unindent();
    writer.to_string()
}
