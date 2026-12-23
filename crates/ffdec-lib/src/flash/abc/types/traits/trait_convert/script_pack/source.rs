// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ScriptPack.convert`/`appendTo` core over genco-as3
//! declaration tokens (Java ScriptPack.java; trait text
//! writer replaced by `decl_tokens`).

use crate::flash::abc::types::method_body::to_source::{
    ConvertMethodBodyItemsWithNamesInputs, ConvertMethodBodyItemsWithNamesOutputs,
};
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitDeclStmtInputs, TraitDeclStmtOutputs,
};
use crate::flash::abc::types::traits::trait_convert::write_imports::args::{
    BuildImportsInputs, BuildImportsOutputs,
};
use std::collections::HashSet;

use ash_abc_core::structured::Script;

use crate::dotted_chain::DottedChain;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::trait_decl_stmt;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::pack::{
    pack_print_ctx, script_pack_stmts,
};
use crate::flash::abc::types::traits::trait_convert::namespaces::GeneratedNamespaces;
use crate::flash::abc::types::traits::trait_convert::write_imports::build_imports;

use super::{ScriptPack, find_body_rc, is_package_kind, simple_kind};
use crate::flash::abc::types::method_body::convert_method_body_items_with_names;
use crate::flash::abc::types::method_cache::CachedMethod;
use crate::flash::abc::types::method_cache::MethodCacheKey;
use crate::ir::lower::program_source;

/// Dialect-side `ScriptPack` conversion behavior
/// (see `super::ScriptPackExt`).
pub trait ScriptPackSourceExt {
    /// Pre-converts into a scratch pass (Java
    /// `ScriptPack.convert`).
    fn convert_pack(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        used_deobfuscations: &HashSet<String>,
    ) -> bool;

    /// Script-initializer emptiness pre-pass arm.
    fn prepass_initializer_empty(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        used_deobfuscations: &HashSet<String>,
        script: &Script,
    ) -> bool;

    /// Script text source (AST print path).
    fn to_source_pack_source(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        script_initializer_is_empty: bool,
        used_deobfuscations: &HashSet<String>,
        generated: &mut GeneratedNamespaces,
    ) -> String;
}

impl ScriptPackSourceExt for ScriptPack {
    /// Pre-converts into a scratch pass (Java
    /// `ScriptPack.convert`, ScriptPack.java:262-290):
    /// the script initializer when simple/empty, then every pack
    /// trait (`convertPackaged` for package-kind names, `convert`
    /// otherwise), populating shared `ConvertData` before
    /// `to_source_pack_source` prints. Returns whether the script
    /// initializer is empty.
    fn convert_pack(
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
        let prev_prepass = convert_data.prepass;
        convert_data.prepass = true;
        let script_initializer_is_empty = self.prepass_initializer_empty(
            abc_index,
            convert_data,
            swf_version,
            used_deobfuscations,
            script,
        );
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
                    &BuildImportsInputs {
                        abc: &self.abc,
                        abc_index,
                        traits: std::slice::from_ref(&trait_),
                        method_index: -1,
                        script_index: self.script_index,
                        class_index: -1,
                        is_static: false,
                        ignore_package: Some(&pkg_chain),
                    },
                    &mut BuildImportsOutputs {
                        fully_qualified_names: &mut fresh_fqn,
                        generated: &mut generated,
                    },
                );
                let _ = trait_decl_stmt(
                    &fresh_fqn,
                    &TraitDeclStmtInputs {
                        abc: &self.abc,
                        abc_index,
                        trait_: &trait_,
                        swf_version,
                        is_static: false,
                        class_index: -1,
                        script_index: self.script_index,
                        inside_interface: false,
                    },
                    &mut TraitDeclStmtOutputs {
                        convert_data,
                        generated: &mut generated,
                    },
                );
            } else {
                let _ = trait_decl_stmt(
                    &[],
                    &TraitDeclStmtInputs {
                        abc: &self.abc,
                        abc_index,
                        trait_: &trait_,
                        swf_version,
                        is_static: false,
                        class_index: -1,
                        script_index: self.script_index,
                        inside_interface: false,
                    },
                    &mut TraitDeclStmtOutputs {
                        convert_data,
                        generated: &mut generated,
                    },
                );
            }
        }
        convert_data.prepass = prev_prepass;
        script_initializer_is_empty
    }

    /// Prepass conversion of the script initializer
    /// (Java `ScriptPack.convert` cache probe):
    /// true when the initializer is empty.
    fn prepass_initializer_empty(
        &self,
        abc_index: &AbcIndexing,
        convert_data: &mut ConvertData,
        swf_version: i32,
        used_deobfuscations: &HashSet<String>,
        script: &Script,
    ) -> bool {
        let mut script_initializer_is_empty = true;
        if (self.is_simple || self.trait_indices.is_empty())
            && let Some(body_rc) = find_body_rc(&self.abc, script.init_method)
        {
            let key = MethodCacheKey {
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
                let (items, local_reg_names) = convert_method_body_items_with_names(
                    &[],
                    true,
                    TRAIT_SCRIPT_INITIALIZER,
                    Some(script.traits.clone()),
                    used_deobfuscations,
                    &ConvertMethodBodyItemsWithNamesInputs {
                        abc: &self.abc,
                        abc_index,
                        body: &body_rc,
                        swf_version,
                        script_index: self.script_index,
                        class_index: -1,
                        call_stack: vec![body_rc.clone()],
                        path: "",
                    },
                    &mut ConvertMethodBodyItemsWithNamesOutputs {
                        convert_data,
                        seen_methods: &mut seen,
                    },
                );
                convert_data.store_method(
                    key,
                    CachedMethod {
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
        script_initializer_is_empty
    }

    /// Script text source (AST print path): the same IR
    /// statements lowered to the asc AST and printed.
    fn to_source_pack_source(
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
        program_source(&ctx, &stmts)
    }
}
