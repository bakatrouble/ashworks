// SPDX-License-Identifier: LGPL-3.0-or-later
//! Token-stream compatibility wrapper for `write_imports`
//! (tests / legacy item printers; production declarations use
//! `build_imports`).

use genco::quote_in;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use super::super::namespaces::GeneratedNamespaces;
use super::build_imports;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::graph::dotted_chain::DottedChain;

/// whether anything was written).
#[expect(
    clippy::too_many_arguments,
    reason = "Java writeImports arity mirrors the upstream signature"
)]
pub fn write_imports(
    out: &mut genco_lang_as3::Tokens,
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
    for imp in &block.import_names {
        quote_in!(*out => import $imp; $['\r']);
    }
    if !block.use_names.is_empty() {
        if block.has_import {
            quote_in!(*out => $['\r']);
        }
        for name in &block.use_names {
            quote_in!(*out => use namespace $name; $['\r']);
        }
    }
    if let Some(pragma) = &block.pragma {
        if block.use_names.is_empty() && block.has_import {
            quote_in!(*out => $['\r']);
        }
        quote_in!(*out => use $pragma; $['\r']);
    }
    if block.has_import || block.has_use {
        quote_in!(*out => $['\r']);
    }
    block.has_import || block.has_use
}
