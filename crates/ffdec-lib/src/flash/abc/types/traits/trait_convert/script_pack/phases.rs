// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ScriptPack.appendTo` phases (split of
//! `script_pack::source` for the layout gate).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

use super::dispatch::write_trait_dispatch;
use super::{ScriptPack, is_package_kind, simple_kind};

/// Include lines for the non-simple script
/// pack (Java `appendTo` script_N branch).
pub(super) fn write_include_lines(
    writer: &mut GraphTextWriter,
    pool: &Avm2ConstantPool,
    traits: &[Trait],
    used_deobfuscations: &HashSet<String>,
) {
    for trait_ in traits {
        if trait_.tag() == 0 || trait_.tag() == 6 {
            continue;
        }
        if !is_package_kind(simple_kind(pool, trait_)) {
            continue;
        }
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        let full = pool
            .multiname_get_name_with_namespace(name_idx, used_deobfuscations, false)
            .to_string();
        writer.append(&format!("include \"{}.as\";", full.replace('.', "/")));
        writer.new_line();
    }
    writer.new_line();
}

/// Remaining non-slotconst traits, bare
/// (Java `appendTo` second phase).
#[allow(
    clippy::too_many_arguments,
    reason = "Java appendTo phase arity mirrors the upstream signature"
)]
pub(super) fn write_bare_traits(
    writer: &mut GraphTextWriter,
    abc: &Rc<abc::structured::Abc>,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    pkg_chain: &DottedChain,
    remaining: &mut Vec<Trait>,
    first: &mut bool,
    fully_qualified_names: &[DottedChain],
) {
    let mut index = 0_usize;
    while index < remaining.len() {
        if remaining[index].tag() == 0 || remaining[index].tag() == 6 {
            index += 1;
            continue;
        }
        if !*first {
            writer.new_line();
        }
        let trait_ = remaining[index].clone();
        write_trait_dispatch(
            writer,
            abc,
            abc_index,
            &trait_,
            convert_data,
            swf_version,
            script_index,
            pkg_chain,
            fully_qualified_names,
        );
        *first = false;
        remaining.remove(index);
    }
}

/// Slotconst traits last (assigned ones were
/// printed by the script initializer).
#[allow(
    clippy::too_many_arguments,
    reason = "Java appendTo phase arity mirrors the upstream signature"
)]
pub(super) fn write_slotconst_traits(
    pack: &ScriptPack,
    writer: &mut GraphTextWriter,
    abc_index: &AbcIndexing,
    pool: &Avm2ConstantPool,
    convert_data: &mut ConvertData,
    swf_version: i32,
    pkg_chain: &DottedChain,
    remaining: &[Trait],
    first: &mut bool,
    fully_qualified_names: &mut Vec<DottedChain>,
) {
    for trait_ in remaining {
        if convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if !*first {
            writer.new_line();
        }
        if is_package_kind(simple_kind(pool, trait_)) {
            pack.write_packaged(
                writer,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                fully_qualified_names,
            );
        } else {
            write_trait_dispatch(
                writer,
                &pack.abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                pack.script_index,
                pkg_chain,
                fully_qualified_names,
            );
        }
        *first = false;
    }
}
