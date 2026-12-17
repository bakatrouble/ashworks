// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-trait script-level dispatch (split of
//! `script_pack` for the layout gate).

use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

use super::super::class_trait::class_trait_to_string;

/// Per-trait dispatch (Java polymorphic
/// `Trait.toString` at script level,
/// `classIndex = -1`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
pub(super) fn write_trait_dispatch(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    package_name: &DottedChain,
    fully_qualified_names: &[DottedChain],
) {
    let _ = package_name;
    match trait_.tag() {
        0 | 6 => super::super::slot_const_to_string(
            writer,
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            false,
            -1,
            script_index,
            false,
            fully_qualified_names,
        ),
        1..=3 => super::super::method_trait_to_string(
            writer,
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            false,
            -1,
            script_index,
            false,
            fully_qualified_names,
        ),
        5 => super::super::function_trait_to_string(
            writer,
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            false,
            -1,
            script_index,
            false,
            fully_qualified_names,
        ),
        4 => class_trait_to_string(
            writer,
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            script_index,
            fully_qualified_names,
        ),
        _ => {}
    }
}
