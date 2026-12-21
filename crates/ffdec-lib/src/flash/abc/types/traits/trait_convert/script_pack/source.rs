// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ScriptPack.convert`/`appendTo` core over genco-as3
//! declaration tokens (Java ScriptPack.java; trait text
//! writer replaced by `decl_tokens`).

use genco::quote_in;
use std::collections::HashSet;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::trait_decl_stmt;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::pack::{
    pack_print_ctx, script_pack_stmts, script_pack_tokens,
};
use crate::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use crate::flash::abc::types::traits::trait_convert::write_imports::build_imports;
use crate::graph::dotted_chain::DottedChain;

use super::{ScriptPack, find_body_rc, is_package_kind, simple_kind};

impl ScriptPack {
    /// Pre-converts into a scratch pass (Java
    /// `ScriptPack.convert`, ScriptPack.java:262-290):
    /// the script initializer when simple/empty, then every pack
    /// trait (`convertPackaged` for package-kind names, `convert`
    /// otherwise), populating shared `ConvertData` before
    /// `to_source_pack_tokens` prints. Returns whether the script
    /// initializer is empty.
    #[expect(
        clippy::too_many_lines,
        reason = "Java ScriptPack.convert arity/body mirrors the upstream method"
    )]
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
        let prev_prepass = convert_data.prepass;
        convert_data.prepass = true;
        if (self.is_simple || self.trait_indices.is_empty())
            && let Some(body_rc) = find_body_rc(&self.abc, script.init_method)
        {
            let key = crate::flash::abc::types::method_cache::MethodCacheKey {
                method: script.init_method,
                class_index: -1,
                script_index: self.script_index,
                is_static: true,
                initializer: TRAIT_SCRIPT_INITIALIZER,
            };
            let cached = if let Some(cached) = convert_data.cached_method(&key) {
                cached
            } else {
                let mut seen: HashSet<i32> = HashSet::new();
                let (items, local_reg_names) =
                    crate::flash::abc::types::method_body::convert_method_body_items_with_names(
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
                convert_data.store_method(
                    key,
                    crate::flash::abc::types::method_cache::CachedMethod {
                        body: items,
                        seen_methods: seen,
                        used_deobfuscations: used_deobfuscations.clone(),
                        local_reg_names,
                    },
                )
            };
            script_initializer_is_empty =
                cached.body.stmts.iter().all(crate::ir::Stmt::is_empty_stmt);
        }
        let pool = Avm2ConstantPool::new(self.abc.clone());
        let mut generated = GeneratedNamespaces::new();
        for trait_index in &self.trait_indices {
            let Some(trait_) = script.traits.get(*trait_index).cloned() else {
                continue;
            };
            if is_package_kind(simple_kind(&pool, &trait_)) {
                let name_idx = i32::try_from(trait_.name).unwrap_or(0);
                let pkg_chain = pool
                    .multiname_get_name_with_namespace(name_idx, &HashSet::new(), true)
                    .get_without_last();
                let mut fresh_fqn: Vec<DottedChain> = Vec::new();
                let _ = build_imports(
                    &self.abc,
                    abc_index,
                    std::slice::from_ref(&trait_),
                    -1,
                    self.script_index,
                    -1,
                    false,
                    Some(&pkg_chain),
                    &mut fresh_fqn,
                    &mut generated,
                );
                let _ = trait_decl_stmt(
                    &self.abc,
                    abc_index,
                    &trait_,
                    convert_data,
                    swf_version,
                    false,
                    -1,
                    self.script_index,
                    false,
                    &fresh_fqn,
                    &mut generated,
                );
            } else {
                let _ = trait_decl_stmt(
                    &self.abc,
                    abc_index,
                    &trait_,
                    convert_data,
                    swf_version,
                    false,
                    -1,
                    self.script_index,
                    false,
                    &[],
                    &mut generated,
                );
            }
        }
        convert_data.prepass = prev_prepass;
        script_initializer_is_empty
    }

    /// Script text tokens (Java `ScriptPack.appendTo` core)
    /// using the genco-as3 declaration builder.
    #[must_use]
    pub fn to_source_pack_tokens(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
        generated: &mut GeneratedNamespaces,
    ) -> genco_lang_as3::Tokens {
        script_pack_tokens(
            self,
            abc_index,
            convert_data,
            swf_version,
            script_initializer_is_empty,
            used_deobfuscations,
            generated,
        )
    }

    /// Script text source (AST print path): the same IR
    /// statements lowered to the asc AST and printed.
    #[must_use]
    pub fn to_source_pack_source(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
        generated: &mut GeneratedNamespaces,
    ) -> String {
        let stmts = script_pack_stmts(
            self,
            abc_index,
            convert_data,
            swf_version,
            script_initializer_is_empty,
            used_deobfuscations,
            generated,
        );
        let ctx = pack_print_ctx(self, abc_index, swf_version);
        crate::ir::lower::program_source(&ctx, &stmts)
    }

    /// Compatibility token-stream wrapper for tests/old callers;
    /// production uses [`Self::to_source_pack_tokens`].
    pub fn to_source_pack(
        &self,
        out: &mut genco_lang_as3::Tokens,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
    ) {
        let mut generated = GeneratedNamespaces::new();
        let tokens = self.to_source_pack_tokens(
            abc_index,
            convert_data,
            swf_version,
            script_initializer_is_empty,
            used_deobfuscations,
            &mut generated,
        );
        quote_in!(*out => $tokens);
    }
}
