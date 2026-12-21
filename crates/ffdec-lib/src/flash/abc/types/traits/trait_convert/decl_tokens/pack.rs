// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script pack declaration conversion to IR statements
//! (Java `ScriptPack.appendTo` output).

use std::collections::HashSet;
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
use super::class_setup::initializer_body;

#[allow(
    clippy::too_many_arguments,
    reason = "Java toStringPackaged arity mirrors the upstream signature"
)]
fn packaged_trait_stmt(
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
        &pack.abc,
        abc_index,
        std::slice::from_ref(trait_),
        -1,
        pack.script_index,
        -1,
        false,
        Some(&pkg_chain),
        fully_qualified_names,
        generated,
    );
    let body = trait_decl_stmt(
        &pack.abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        false,
        -1,
        pack.script_index,
        false,
        fully_qualified_names.as_slice(),
        generated,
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
fn directive_stmts(
    block: &crate::flash::abc::types::traits::trait_convert::write_imports::ImportBlock,
) -> Vec<Stmt> {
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
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    clippy::too_many_lines,
    reason = "Java appendTo arity mirrors the upstream signature"
)]
#[must_use]
pub fn script_pack_stmts(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_initializer_is_empty: bool,
    used_deobfuscations: &HashSet<String>,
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
    let mut out: Vec<Stmt> = Vec::new();
    if !pack.is_simple && pack.trait_indices.is_empty() {
        out.extend(include_stmts(&pool, script, used_deobfuscations));
    }
    let mut remaining: Vec<Trait> = pack
        .trait_indices
        .iter()
        .filter_map(|index| script.traits.get(*index).cloned())
        .collect();
    let mut fully_qualified_names: Vec<DottedChain> = Vec::new();
    let mut index = 0_usize;
    while index < remaining.len() {
        if !is_package_kind(simple_kind(&pool, &remaining[index])) {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        if let Some(stmt) = packaged_trait_stmt(
            pack,
            abc_index,
            &trait_,
            convert_data,
            swf_version,
            &mut fully_qualified_names,
            generated,
        ) {
            out.push(stmt);
        }
    }
    let prints_sinit =
        (pack.is_simple || pack.trait_indices.is_empty()) && !script_initializer_is_empty;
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
        let block = build_imports(
            abc,
            abc_index,
            &remaining.clone(),
            method_index,
            pack.script_index,
            -1,
            true,
            None,
            &mut fully_qualified_names,
            generated,
        );
        out.extend(directive_stmts(&block));
    }
    let mut index = 0_usize;
    while index < remaining.len() {
        if remaining[index].tag() == 0 || remaining[index].tag() == 6 {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        out.extend(trait_decl_stmt(
            abc,
            abc_index,
            &trait_,
            convert_data,
            swf_version,
            false,
            -1,
            pack.script_index,
            false,
            fully_qualified_names.as_slice(),
            generated,
        ));
    }
    for trait_ in &remaining {
        if convert_data.has_assigned_value(&crate::flash::abc::types::convert_data::TraitKey::of(
            trait_,
        )) {
            continue;
        }
        if is_package_kind(simple_kind(&pool, trait_)) {
            if let Some(stmt) = packaged_trait_stmt(
                pack,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                &mut fully_qualified_names,
                generated,
            ) {
                out.push(stmt);
            }
        } else {
            out.extend(trait_decl_stmt(
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                false,
                -1,
                pack.script_index,
                false,
                fully_qualified_names.as_slice(),
                generated,
            ));
        }
    }
    if prints_sinit
        && let Some(stmt) = sinit_stmt(
            pack,
            abc,
            abc_index,
            script,
            convert_data,
            swf_version,
            used_deobfuscations,
        )
    {
        out.push(stmt);
    }
    out
}

/// Script initializer statement (Java `ScriptPack.appendTo`
/// script-init tail).
#[allow(
    clippy::too_many_arguments,
    reason = "Java appendTo arity mirrors the upstream signature"
)]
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
    let key = crate::flash::abc::types::method_cache::MethodCacheKey {
        method: script.init_method,
        class_index: -1,
        script_index: pack.script_index,
        is_static: true,
        initializer: crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER,
    };
    let cached =
        crate::flash::abc::types::method_cache::cached_or_convert(convert_data, key, |cd| {
            let mut seen: HashSet<i32> = HashSet::new();
            let (items, local_reg_names) =
                crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                    abc,
                    abc_index,
                    &body_rc,
                    swf_version,
                    pack.script_index,
                    -1,
                    cd,
                    vec![body_rc.clone()],
                    "",
                    &[],
                    true,
                    crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER,
                    Some(script.traits.clone()),
                    &mut seen,
                    used_deobfuscations,
                );
            crate::flash::abc::types::method_cache::CachedMethod {
                body: items,
                seen_methods: seen,
                used_deobfuscations: used_deobfuscations.clone(),
                local_reg_names,
            }
        });
    Some(Stmt::As3InlineBody(Box::new(initializer_body(
        abc,
        &body_rc,
        &cached,
        &[],
    ))))
}

/// Script text tokens: convert to IR statements and print
/// (Java `ScriptPack.appendTo` core).
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    reason = "Java appendTo arity mirrors the upstream signature"
)]
#[must_use]
pub fn script_pack_tokens(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_initializer_is_empty: bool,
    used_deobfuscations: &HashSet<String>,
    generated: &mut GeneratedNamespaces,
) -> genco_lang_as3::Tokens {
    let stmts = script_pack_stmts(
        pack,
        abc_index,
        convert_data,
        swf_version,
        script_initializer_is_empty,
        used_deobfuscations,
        generated,
    );
    let ctx = pack_print_ctx(pack, abc_index, swf_version);
    let text = crate::ir::lower::program_source(&ctx, &stmts);
    let mut out = genco_lang_as3::Tokens::new();
    out.append(text.as_str());
    out
}
/// Print context for a script pack (both print paths).
pub(crate) fn pack_print_ctx(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    swf_version: i32,
) -> crate::ir::names::PrintCtx {
    crate::ir::names::PrintCtx {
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
