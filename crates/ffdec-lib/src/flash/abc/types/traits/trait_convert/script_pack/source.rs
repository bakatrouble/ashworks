// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ScriptPack.convert`/`appendTo` core +
//! `Trait.toStringPackaged` core (split of
//! `script_pack` for the layout gate; see
//! `super` module doc).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::method_body::{convert_method_body_items, write_method_body_items};
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::graph_text_writer::TRAIT_SCRIPT_INITIALIZER;
use crate::graph::dotted_chain::DottedChain;

use super::dispatch::write_trait_dispatch;
use super::{ScriptPack, find_body_rc, is_package_kind, simple_kind};

impl ScriptPack {
    /// Pre-converts the script initializer
    /// (Java `ScriptPack.convert` core);
    /// returns whether it is empty.
    pub fn convert_pack(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        used_deobfuscations: &HashSet<String>,
    ) -> bool {
        let Some(script) = self
            .abc
            .scripts
            .get(usize::try_from(self.script_index).unwrap_or(usize::MAX))
        else {
            return true;
        };
        if !(self.is_simple || self.trait_indices.is_empty()) {
            return true;
        }
        let Some(body_rc) = find_body_rc(&self.abc, script.init_method) else {
            return true;
        };
        let mut seen: HashSet<i32> = HashSet::new();
        let items = convert_method_body_items(
            &self.abc,
            abc_index,
            &body_rc,
            swf_version,
            self.script_index,
            -1,
            convert_data,
            vec![body_rc.clone()],
            "",
            &[],
            true,
            TRAIT_SCRIPT_INITIALIZER,
            Some(script.traits.clone()),
            &mut seen,
            used_deobfuscations,
        );
        items.iter().all(|item| item.is_empty())
    }

    /// Writes the packaged form of one trait
    /// (Java `Trait.toStringPackaged` core;
    /// imports deferred).
    fn write_packaged(
        &self,
        writer: &mut GraphTextWriter,
        abc_index: &AbcIndexing,
        trait_: &Trait,
        convert_data: &mut ConvertData,
        swf_version: i32,
        fully_qualified_names: &[DottedChain],
    ) {
        let pool = Avm2ConstantPool::new(self.abc.clone());
        if !is_package_kind(simple_kind(&pool, trait_)) {
            return;
        }
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        let nsname = pool
            .multiname_simple_namespace_name(name_idx)
            .map_or_else(String::new, |chain| chain.to_string());
        writer.append("package");
        if !nsname.is_empty() {
            writer.append(" ");
            writer.append(&nsname);
        }
        writer.start_block();
        let pkg_chain = pool
            .multiname_get_name_with_namespace(name_idx, &HashSet::new(), true)
            .get_without_last();
        write_trait_dispatch(
            writer,
            &self.abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            self.script_index,
            &pkg_chain,
            fully_qualified_names,
        );
        writer.end_block();
        writer.new_line();
    }

    /// Script text generation (Java
    /// `ScriptPack.appendTo` core; imports
    /// deferred).
    #[allow(
        clippy::too_many_arguments,
        reason = "Java appendTo arity mirrors the upstream signature"
    )]
    pub fn to_source_pack(
        &self,
        writer: &mut GraphTextWriter,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
    ) {
        let abc = &self.abc;
        let pool = Avm2ConstantPool::new(abc.clone());
        let Some(script) = abc
            .scripts
            .get(usize::try_from(self.script_index).unwrap_or(usize::MAX))
        else {
            return;
        };
        let mut first = true;
        if !self.is_simple && self.trait_indices.is_empty() {
            write_include_lines(writer, &pool, &script.traits, used_deobfuscations);
        }

        let mut remaining: Vec<Trait> = self
            .trait_indices
            .iter()
            .filter_map(|index| script.traits.get(*index).cloned())
            .collect();
        let pkg_chain = DottedChain::parse_no_suffix(Some(&self.package_name));

        self.write_packaged_traits(
            writer,
            abc_index,
            &pool,
            convert_data,
            swf_version,
            &mut remaining,
            &mut first,
        );
        if !first {
            writer.new_line();
        }
        first = true;
        write_bare_traits(
            writer,
            abc,
            abc_index,
            convert_data,
            swf_version,
            self.script_index,
            &pkg_chain,
            &mut remaining,
            &mut first,
        );
        write_slotconst_traits(
            self,
            writer,
            abc_index,
            &pool,
            convert_data,
            swf_version,
            &pkg_chain,
            &remaining,
            &mut first,
        );
        self.write_sinit_body(
            writer,
            abc_index,
            convert_data,
            swf_version,
            script_initializer_is_empty,
            used_deobfuscations,
            &mut first,
        );
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Java appendTo phase arity mirrors the upstream signature"
    )]
    fn write_packaged_traits(
        &self,
        writer: &mut GraphTextWriter,
        abc_index: &AbcIndexing,
        pool: &Avm2ConstantPool,
        convert_data: &mut ConvertData,
        swf_version: i32,
        remaining: &mut Vec<Trait>,
        first: &mut bool,
    ) {
        let mut index = 0_usize;
        while index < remaining.len() {
            if !is_package_kind(simple_kind(pool, &remaining[index])) {
                index += 1;
                continue;
            }
            if !*first {
                writer.new_line();
            }
            let trait_ = remaining[index].clone();
            self.write_packaged(writer, abc_index, &trait_, convert_data, swf_version, &[]);
            *first = false;
            remaining.remove(index);
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Java appendTo phase arity mirrors the upstream signature"
    )]
    fn write_sinit_body(
        &self,
        writer: &mut GraphTextWriter,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
        first: &mut bool,
    ) {
        let abc = &self.abc;
        let Some(script) = abc
            .scripts
            .get(usize::try_from(self.script_index).unwrap_or(usize::MAX))
        else {
            return;
        };
        let Some(body_rc) = find_body_rc(abc, script.init_method) else {
            return;
        };
        if (self.is_simple || self.trait_indices.is_empty()) && !script_initializer_is_empty {
            if !*first {
                writer.new_line();
            }
            let mut seen: HashSet<i32> = HashSet::new();
            let items = convert_method_body_items(
                abc,
                abc_index,
                &body_rc,
                swf_version,
                self.script_index,
                -1,
                convert_data,
                vec![body_rc.clone()],
                "",
                &[],
                true,
                TRAIT_SCRIPT_INITIALIZER,
                Some(script.traits.clone()),
                &mut seen,
                used_deobfuscations,
            );
            write_method_body_items(
                writer,
                abc,
                &body_rc,
                &items,
                swf_version,
                self.script_index,
                -1,
                vec![body_rc.clone()],
                &[],
                &seen,
                used_deobfuscations,
            );
            *first = false;
        }
    }
}

/// Include lines for the non-simple script
/// pack (Java `appendTo` script_N branch).
fn write_include_lines(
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
fn write_bare_traits(
    writer: &mut GraphTextWriter,
    abc: &Rc<abc::structured::Abc>,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    pkg_chain: &DottedChain,
    remaining: &mut Vec<Trait>,
    first: &mut bool,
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
            &[],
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
fn write_slotconst_traits(
    pack: &ScriptPack,
    writer: &mut GraphTextWriter,
    abc_index: &AbcIndexing,
    pool: &Avm2ConstantPool,
    convert_data: &mut ConvertData,
    swf_version: i32,
    pkg_chain: &DottedChain,
    remaining: &[Trait],
    first: &mut bool,
) {
    for trait_ in remaining {
        if convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if !*first {
            writer.new_line();
        }
        if is_package_kind(simple_kind(pool, trait_)) {
            pack.write_packaged(writer, abc_index, trait_, convert_data, swf_version, &[]);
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
                &[],
            );
        }
        *first = false;
    }
}
