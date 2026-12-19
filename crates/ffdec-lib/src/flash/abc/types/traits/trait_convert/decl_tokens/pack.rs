// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script pack declaration tokens (Java
//! `ScriptPack.appendTo` output).

use std::collections::HashSet;

use abc::structured::Trait;
use genco::quote;
use genco_as3::Tokens;
use genco_as3::helpers::{
    ImportDirectiveItem, IncludeItem, PackageItem, UseNamespaceItem, UsePragmaItem,
};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::script_pack::{
    ScriptPack, find_body_rc, is_package_kind, simple_kind,
};
use crate::flash::abc::types::traits::trait_convert::write_imports::{ImportBlock, build_imports};
use crate::graph::dotted_chain::DottedChain;

use super::super::namespaces::GeneratedNamespaces;
use super::class::trait_decl_tokens;

fn use_tokens(block: &ImportBlock) -> Tokens {
    let mut out = Tokens::new();
    for name in &block.use_names {
        out.append(UseNamespaceItem::new(name));
        out.push();
    }
    if let Some(pragma) = &block.pragma {
        let items: Tokens = quote!($(pragma.as_str()));
        out.append(UsePragmaItem::new(&items));
        out.push();
    }
    out
}

fn top_level_imports_tokens(block: &ImportBlock) -> Tokens {
    let mut out = Tokens::new();
    for name in &block.import_names {
        out.append(ImportDirectiveItem::new(name));
        out.push();
    }
    out.append(use_tokens(block));
    out
}

#[allow(
    clippy::too_many_arguments,
    reason = "Java toStringPackaged arity mirrors the upstream signature"
)]
fn packaged_trait_tokens(
    pack: &ScriptPack,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    fully_qualified_names: &mut Vec<DottedChain>,
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    if !is_package_kind(simple_kind(&pool, trait_)) {
        return Tokens::new();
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
    let directive_items: Vec<ImportDirectiveItem> = block
        .import_names
        .iter()
        .map(|name| ImportDirectiveItem::new(name))
        .collect();
    let mut body = use_tokens(&block);
    body.append(trait_decl_tokens(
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
    ));
    PackageItem::tokens_with_directives(&nsname, &directive_items, &body)
}

/// Script text tokens (Java `ScriptPack.appendTo` core).
#[allow(
    clippy::too_many_arguments,
    clippy::implicit_hasher,
    clippy::too_many_lines,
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
) -> Tokens {
    let abc = &pack.abc;
    let pool = Avm2ConstantPool::new(abc.clone());
    let Some(script) = abc
        .scripts
        .get(usize::try_from(pack.script_index).unwrap_or(usize::MAX))
    else {
        return Tokens::new();
    };
    let mut out = Tokens::new();
    if !pack.is_simple && pack.trait_indices.is_empty() {
        for trait_ in &script.traits {
            if trait_.tag() == 0 || trait_.tag() == 6 {
                continue;
            }
            if !is_package_kind(simple_kind(&pool, trait_)) {
                continue;
            }
            let name_idx = i32::try_from(trait_.name).unwrap_or(0);
            // Java ScriptPack.appendTo (ScriptPack.java:347):
            // `getNameWithNamespace(...).toPrintableString(...)`
            // before the `.` → `/` include-path rewrite.
            let full = {
                let chain =
                    pool.multiname_get_name_with_namespace(name_idx, used_deobfuscations, false);
                let mut used = used_deobfuscations.clone();
                chain.to_printable_string(&mut used, None, true)
            };
            out.append(IncludeItem::tokens(&format!(
                "{}.as",
                full.replace('.', "/")
            )));
            out.push();
        }
        out.push();
    }
    let mut remaining: Vec<Trait> = pack
        .trait_indices
        .iter()
        .filter_map(|index| script.traits.get(*index).cloned())
        .collect();
    let pkg_chain = DottedChain::parse_no_suffix(Some(&pack.package_name));
    let mut fully_qualified_names: Vec<DottedChain> = Vec::new();
    let mut index = 0_usize;
    while index < remaining.len() {
        if !is_package_kind(simple_kind(&pool, &remaining[index])) {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        out.append(packaged_trait_tokens(
            pack,
            abc_index,
            &trait_,
            convert_data,
            swf_version,
            &mut fully_qualified_names,
            generated,
        ));
        out.push();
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
        out.append(top_level_imports_tokens(&block));
    }
    let mut index = 0_usize;
    while index < remaining.len() {
        if remaining[index].tag() == 0 || remaining[index].tag() == 6 {
            index += 1;
            continue;
        }
        let trait_ = remaining.remove(index);
        out.append(trait_decl_tokens(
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
        out.push();
    }
    for trait_ in &remaining {
        if convert_data.has_assigned_value(&crate::flash::abc::types::convert_data::TraitKey::of(
            trait_,
        )) {
            continue;
        }
        if is_package_kind(simple_kind(&pool, trait_)) {
            out.append(packaged_trait_tokens(
                pack,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                &mut fully_qualified_names,
                generated,
            ));
        } else {
            out.append(trait_decl_tokens(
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
        out.push();
    }
    if prints_sinit && let Some(body_rc) = find_body_rc(abc, script.init_method) {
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
        out.append(
            crate::flash::abc::types::method_body::method_body_tokens_full_with_names(
                abc,
                &body_rc,
                &cached.body,
                swf_version,
                pack.script_index,
                -1,
                vec![body_rc.clone()],
                &[],
                &cached.seen_methods,
                &cached.used_deobfuscations,
                convert_data.heuristic_local_names,
                convert_data.deobfuscation_mode,
                cached.local_reg_names.clone(),
            ),
        );
        out.push();
    }
    let _ = pkg_chain;
    out
}
