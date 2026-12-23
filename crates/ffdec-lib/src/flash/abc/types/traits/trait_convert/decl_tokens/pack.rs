// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script pack declaration conversion to IR statements
//! (Java `ScriptPack.appendTo` output).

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
use std::hash::BuildHasher;
use std::rc::Rc;

use ash_abc_core::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::script_pack::{
    ScriptPack, find_body_rc, is_package_kind, simple_kind,
};
use crate::flash::abc::types::traits::trait_convert::write_imports::build_imports;
use crate::graph::dotted_chain::DottedChain;
use crate::ir::Stmt;

use super::super::namespaces::GeneratedNamespaces;
use super::class::trait_decl_stmt;
use super::class_setup::cached_initializer_method;
use super::pack_phases::{
    PackStmtsCtx, drain_decl_traits, drain_packaged_traits, finish_remaining_traits,
    pack_directives,
};
use crate::flash::abc::types::method_body::convert_method_body_items_with_names;
use crate::flash::abc::types::method_cache::CachedMethod;
use crate::flash::abc::types::method_cache::MethodCacheKey;
use crate::flash::abc::types::method_cache::cached_or_convert;
use crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER;
use crate::flash::abc::types::traits::trait_convert::write_imports::ImportBlock;
use crate::ir::names::PrintCtx;

pub(super) fn packaged_trait_stmt(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    fully_qualified_names: &mut Vec<DottedChain>,
    generated: &mut GeneratedNamespaces,
) -> Option<Stmt> {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    if !is_package_kind(simple_kind(&pool, trait_)) {
        return None;
    }
    let name_idx = i32::try_from(trait_.name).unwrap_or(0);
    // Java `toStringPackaged` (Trait.java:986-996):
    // the package name prints via `toPrintableString`
    // (`§...§` per invalid part), not the raw chain.
    let nsname = pool
        .multiname_simple_namespace_name(name_idx)
        .map_or_else(String::new, |chain| {
            let mut used: HashSet<String> = HashSet::new();
            chain.to_printable_string(&mut used, None, true)
        });
    let pkg_chain = pool
        .multiname_get_name_with_namespace(name_idx, &HashSet::new(), true)
        .get_without_last();
    let block = build_imports(
        &BuildImportsInputs {
            abc: &pack.abc,
            abc_index,
            traits: std::slice::from_ref(trait_),
            method_index: -1,
            script_index: pack.script_index,
            class_index: -1,
            is_static: false,
            ignore_package: Some(&pkg_chain),
        },
        &mut BuildImportsOutputs {
            fully_qualified_names,
            generated,
        },
    );
    let body = trait_decl_stmt(
        fully_qualified_names.as_slice(),
        &TraitDeclStmtInputs {
            abc: &pack.abc,
            abc_index,
            trait_,
            swf_version,
            is_static: false,
            class_index: -1,
            script_index: pack.script_index,
            inside_interface: false,
        },
        &mut TraitDeclStmtOutputs {
            convert_data,
            generated,
        },
    );
    Some(Stmt::As3Package {
        name: Rc::from(nsname.as_str()),
        imports: block
            .import_names
            .iter()
            .map(|name| Rc::from(name.as_str()))
            .collect(),
        use_names: block
            .use_names
            .iter()
            .map(|name| Rc::from(name.as_str()))
            .collect(),
        pragma: block.pragma.as_ref().map(|p| Rc::from(p.as_str())),
        body,
    })
}

/// Include directives for unpackaged multi-file packs
/// (Java ScriptPack.java:347; `.` → `/` path rewrite).
fn include_stmts(
    pool: &Avm2ConstantPool,
    script: &ash_abc_core::structured::Script,
    used_deobfuscations: &HashSet<String>,
) -> Vec<Stmt> {
    let mut out = Vec::new();
    for trait_ in &script.traits {
        if trait_.tag() == 0 || trait_.tag() == 6 {
            continue;
        }
        if !is_package_kind(simple_kind(pool, trait_)) {
            continue;
        }
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        let full = {
            let chain =
                pool.multiname_get_name_with_namespace(name_idx, used_deobfuscations, false);
            let mut used = used_deobfuscations.clone();
            chain.to_printable_string(&mut used, None, true)
        };
        out.push(Stmt::As3Include(Rc::from(
            format!("{}.as", full.replace('.', "/")).as_str(),
        )));
    }
    out
}

/// Top-level import/use directive statements.
pub(super) fn directive_stmts(block: &ImportBlock) -> Vec<Stmt> {
    let mut out = Vec::new();
    for name in &block.import_names {
        out.push(Stmt::As3Import(Rc::from(name.as_str())));
    }
    for name in &block.use_names {
        out.push(Stmt::As3UseNamespace(Rc::from(name.as_str())));
    }
    if let Some(pragma) = &block.pragma {
        out.push(Stmt::As3UsePragma(Rc::from(pragma.as_str())));
    }
    out
}

/// Script statements (Java `ScriptPack.appendTo` core).
#[must_use]
pub fn script_pack_stmts<S: BuildHasher>(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_initializer_is_empty: bool,
    used_deobfuscations: &HashSet<String, S>,
    generated: &mut GeneratedNamespaces,
) -> Vec<Stmt> {
    let abc = &pack.abc;
    let pool = Avm2ConstantPool::new(abc.clone());
    let Some(script) = abc
        .scripts
        .get(usize::try_from(pack.script_index).unwrap_or(usize::MAX))
    else {
        return Vec::new();
    };
    let used_std: HashSet<String> = used_deobfuscations.iter().cloned().collect();
    let mut ctx = PackStmtsCtx {
        pack,
        abc,
        abc_index,
        pool: &pool,
        convert_data,
        swf_version,
        generated,
    };
    let mut out: Vec<Stmt> = Vec::new();
    if !pack.is_simple && pack.trait_indices.is_empty() {
        out.extend(include_stmts(&pool, script, &used_std));
    }
    let mut remaining: Vec<Trait> = pack
        .trait_indices
        .iter()
        .filter_map(|index| script.traits.get(*index).cloned())
        .collect();
    let mut fqn: Vec<DottedChain> = Vec::new();
    drain_packaged_traits(&mut ctx, &mut remaining, &mut fqn, &mut out);
    let prints_sinit =
        (pack.is_simple || pack.trait_indices.is_empty()) && !script_initializer_is_empty;
    pack_directives(
        &mut ctx,
        script,
        &remaining,
        prints_sinit,
        &mut fqn,
        &mut out,
    );
    drain_decl_traits(&mut ctx, &mut remaining, &mut fqn, &mut out);
    finish_remaining_traits(&mut ctx, &remaining, &mut fqn, &mut out);
    if prints_sinit
        && let Some(stmt) = sinit_stmt(
            pack,
            abc,
            abc_index,
            script,
            ctx.convert_data,
            swf_version,
            &used_std,
        )
    {
        out.push(stmt);
    }
    out
}

/// Script initializer statement (Java `ScriptPack.appendTo`
/// script-init tail).
fn sinit_stmt(
    pack: &ScriptPack,
    abc: &Rc<ash_abc_core::structured::Abc>,
    abc_index: &AbcIndexing,
    script: &ash_abc_core::structured::Script,
    convert_data: &mut ConvertData,
    swf_version: i32,
    used_deobfuscations: &HashSet<String>,
) -> Option<Stmt> {
    let body_rc = find_body_rc(abc, script.init_method)?;
    let key = MethodCacheKey {
        method: script.init_method,
        class_index: -1,
        script_index: pack.script_index,
        is_static: true,
        initializer: TRAIT_SCRIPT_INITIALIZER,
    };
    let cached = cached_or_convert(convert_data, key, |cd| {
        let mut seen: HashSet<i32> = HashSet::new();
        let (items, local_reg_names) = convert_method_body_items_with_names(
            &[],
            true,
            TRAIT_SCRIPT_INITIALIZER,
            Some(script.traits.clone()),
            used_deobfuscations,
            &ConvertMethodBodyItemsWithNamesInputs {
                abc,
                abc_index,
                body: &body_rc,
                swf_version,
                script_index: pack.script_index,
                class_index: -1,
                call_stack: vec![body_rc.clone()],
                path: "",
            },
            &mut ConvertMethodBodyItemsWithNamesOutputs {
                convert_data: cd,
                seen_methods: &mut seen,
            },
        );
        CachedMethod {
            body: items,
            seen_methods: seen,
            used_deobfuscations: used_deobfuscations.clone(),
            local_reg_names,
        }
    });
    Some(Stmt::As3InlineBody(Box::new(cached_initializer_method(
        abc,
        &body_rc,
        &cached,
        &[],
    ))))
}

/// Print context for a script pack (both print paths).
pub(crate) fn pack_print_ctx(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    swf_version: i32,
) -> PrintCtx {
    PrintCtx {
        reg_names: std::collections::HashMap::new(),
        has_abc: true,
        dialect: crate::ir::Dialect::As3,
        temp_declarations: HashSet::new(),
        abc: Some(pack.abc.clone()),
        abc_index: Some(Rc::new(abc_index.clone())),
        fully_qualified_names: Vec::new(),
        swf_version,
    }
}
