// SPDX-License-Identifier: LGPL-3.0-or-later
//! GraphTextWriter compatibility wrapper for `write_imports`
//! (tests / legacy item printers; production declarations use
//! `build_imports`).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use super::super::namespaces::GeneratedNamespaces;
use super::build_imports;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

/// whether anything was written).
#[expect(
    clippy::too_many_arguments,
    reason = "Java writeImports arity mirrors the upstream signature"
)]
pub fn write_imports(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    traits: &[Trait],
    method_index: i32,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    ignore_package: Option<&DottedChain>,
    fully_qualified_names: &mut Vec<DottedChain>,
) -> bool {
    let mut generated = GeneratedNamespaces::new();
    if writer.generated_namespaces_enabled() {
        generated.set_all(writer.generated_namespaces().clone());
    }
    let block = build_imports(
        abc,
        abc_index,
        traits,
        method_index,
        script_index,
        class_index,
        is_static,
        ignore_package,
        fully_qualified_names,
        &mut generated,
    );
    if generated.enabled() {
        writer.set_generated_namespaces(generated.into_map());
    }
    for imp in &block.import_names {
        writer.append("import ");
        writer.append(imp);
        writer.append(";");
        writer.new_line();
    }
    if !block.use_names.is_empty() {
        if block.has_import {
            writer.new_line();
        }
        for name in &block.use_names {
            writer.append("use namespace ");
            writer.append(name);
            writer.append(";");
            writer.new_line();
        }
    }
    if let Some(pragma) = &block.pragma {
        if block.use_names.is_empty() && block.has_import {
            writer.new_line();
        }
        writer.append("use ");
        writer.append(pragma);
        writer.append(";");
        writer.new_line();
    }
    if block.has_import || block.has_use {
        writer.new_line();
    }
    block.has_import || block.has_use
}
