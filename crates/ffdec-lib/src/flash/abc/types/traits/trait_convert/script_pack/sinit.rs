// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script initializer printing split from `script_pack::source`
//! (layout gate) with cached converted-body reuse.

use std::collections::HashSet;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::helpers::graph_text_writer::{GraphTextWriter, TRAIT_SCRIPT_INITIALIZER};

use super::{ScriptPack, find_body_rc};

impl ScriptPack {
    #[allow(
        clippy::too_many_arguments,
        reason = "Java appendTo phase arity mirrors the upstream signature"
    )]
    pub(super) fn write_sinit_body(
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
            let key = crate::flash::abc::types::method_cache::MethodCacheKey {
                method: script.init_method,
                class_index: -1,
                script_index: self.script_index,
                is_static: true,
                initializer: TRAIT_SCRIPT_INITIALIZER,
            };
            let cached = crate::flash::abc::types::method_cache::cached_or_convert(
                convert_data,
                key,
                |cd| {
                    let mut seen: HashSet<i32> = HashSet::new();
                    let (items, local_reg_names) =
                        crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                            abc,
                            abc_index,
                            &body_rc,
                            swf_version,
                            self.script_index,
                            -1,
                            cd,
                            vec![body_rc.clone()],
                            "",
                            &[],
                            true,
                            TRAIT_SCRIPT_INITIALIZER,
                            Some(script.traits.clone()),
                            &mut seen,
                            used_deobfuscations,
                        );
                    crate::flash::abc::types::method_cache::CachedMethod {
                        items,
                        seen_methods: seen,
                        used_deobfuscations: used_deobfuscations.clone(),
                        local_reg_names,
                    }
                },
            );
            crate::flash::abc::types::method_body::write_method_body_items_full_with_names(
                writer,
                abc,
                &body_rc,
                &cached.items,
                swf_version,
                self.script_index,
                -1,
                vec![body_rc.clone()],
                &[],
                &cached.seen_methods,
                &cached.used_deobfuscations,
                convert_data.heuristic_local_names,
                convert_data.deobfuscation_mode,
                cached.local_reg_names.clone(),
            );
            *first = false;
        }
    }
}
