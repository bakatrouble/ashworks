// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ScriptPack.convert`/`appendTo` core +
//! `Trait.toStringPackaged` core (split of
//! `script_pack` for the layout gate; see
//! `super` module doc). `writeImports` is
//! wired with its method-info branch deferred
//! (see `super::super::write_imports`).

use std::collections::HashSet;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::graph_text_writer::TRAIT_SCRIPT_INITIALIZER;
use crate::graph::dotted_chain::DottedChain;

use super::dispatch::write_trait_dispatch;
use super::phases::{write_bare_traits, write_include_lines, write_slotconst_traits};
use super::{ScriptPack, find_body_rc, is_package_kind, simple_kind};

impl ScriptPack {
    /// Pre-converts into a scratch writer (Java
    /// `ScriptPack.convert`, ScriptPack.java:262-290;
    /// the NulWriter pre-pass landed FLEX-229 slice 3b —
    /// previously only the script initializer pre-converted
    /// and trait bodies converted lazily at print time):
    /// the script initializer when simple/empty, then
    /// every pack trait (`convertPackaged` for
    /// package-kind names, `convert` otherwise), populating
    /// the shared `ConvertData` before `to_source_pack`
    /// prints. Returns whether the script initializer
    /// is empty.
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
        let mut script_initializer_is_empty = true;
        if (self.is_simple || self.trait_indices.is_empty())
            && let Some(body_rc) = find_body_rc(&self.abc, script.init_method)
        {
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
            script_initializer_is_empty = items.iter().all(|item| item.is_empty());
        }
        // Trait convert loop (ScriptPack.java:280-290):
        // package-kind names go through convertPackaged
        // (Trait.toStringPackaged), the rest through
        // convert; both with a fresh fully-qualified-name
        // list per trait, into the scratch writer.
        let pool = Avm2ConstantPool::new(self.abc.clone());
        let mut scratch = GraphTextWriter::new();
        for trait_index in &self.trait_indices {
            let Some(trait_) = script.traits.get(*trait_index).cloned() else {
                continue;
            };
            if is_package_kind(simple_kind(&pool, &trait_)) {
                let mut fresh_fqn: Vec<DottedChain> = Vec::new();
                self.write_packaged(
                    &mut scratch,
                    abc_index,
                    &trait_,
                    convert_data,
                    swf_version,
                    &mut fresh_fqn,
                );
            } else {
                write_trait_dispatch(
                    &mut scratch,
                    &self.abc,
                    abc_index,
                    &trait_,
                    convert_data,
                    swf_version,
                    self.script_index,
                    &DottedChain::empty(),
                    &[],
                );
            }
        }
        script_initializer_is_empty
    }

    /// Writes the packaged form of one trait
    /// (Java `Trait.toStringPackaged` core).
    #[allow(
        clippy::too_many_arguments,
        reason = "Java toStringPackaged arity mirrors the upstream signature"
    )]
    pub(super) fn write_packaged(
        &self,
        writer: &mut GraphTextWriter,
        abc_index: &AbcIndexing,
        trait_: &Trait,
        convert_data: &mut ConvertData,
        swf_version: i32,
        fully_qualified_names: &mut Vec<DottedChain>,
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
        super::super::write_imports(
            writer,
            &self.abc,
            abc_index,
            std::slice::from_ref(trait_),
            -1,
            self.script_index,
            -1,
            false,
            Some(&pkg_chain),
            fully_qualified_names,
        );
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
    /// `ScriptPack.appendTo` core).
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
        let mut fully_qualified_names: Vec<DottedChain> = Vec::new();

        self.write_packaged_traits(
            writer,
            abc_index,
            &pool,
            convert_data,
            swf_version,
            &mut remaining,
            &mut first,
            &mut fully_qualified_names,
        );
        if !first {
            writer.new_line();
        }
        // Imports for the traits remaining outside
        // the package block plus the script
        // initializer (Java ScriptPack.java:383-407,
        // after the packaged loop at :359-381; the
        // packaged traits print their own imports
        // inside `package{...}` via
        // Trait.toStringPackaged, Trait.java:986-998).
        let prints_sinit =
            (self.is_simple || self.trait_indices.is_empty()) && !script_initializer_is_empty;
        let needs_sinit_deps = prints_sinit
            || remaining
                .iter()
                .any(|trait_| trait_.tag() == 0 || trait_.tag() == 6);
        if !remaining.is_empty() || prints_sinit {
            let method_index = if needs_sinit_deps {
                i32::try_from(script.init_method).unwrap_or(-1)
            } else {
                -1
            };
            super::super::write_imports(
                writer,
                abc,
                abc_index,
                &remaining.clone(),
                method_index,
                self.script_index,
                -1,
                true,
                None,
                &mut fully_qualified_names,
            );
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
            &fully_qualified_names,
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
            &mut fully_qualified_names,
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
        fully_qualified_names: &mut Vec<DottedChain>,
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
            self.write_packaged(
                writer,
                abc_index,
                &trait_,
                convert_data,
                swf_version,
                fully_qualified_names,
            );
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
            crate::flash::abc::types::method_body::write_method_body_items_full(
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
                convert_data.heuristic_local_names,
                convert_data.deobfuscation_mode,
            );
            *first = false;
        }
    }
}
