// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class initializer cache and constructor/helper tokens
//! (split from `decl_tokens::class` for the layout gate).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Abc;
use genco::quote;
use genco_as3::Tokens;
use genco_as3::helpers::{ClassItem, FunctionItem, InterfaceItem};

use crate::flash::abc::avm2::avm2_constant_pool::{Avm2ConstantPool, namespace_kind_to_prefix};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_cache::{CachedMethod, CachedMethodRef, MethodCacheKey};
use crate::flash::helpers::graph_text_writer::{
    TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;

use super::common::owned_parameters;

pub(super) fn prefix_lines(lines: &[String], decl: Tokens) -> Tokens {
    if lines.is_empty() {
        return decl;
    }
    let mut out = Tokens::new();
    for line in lines {
        let line = line.clone();
        out.append(quote!($line));
        out.push();
    }
    out.append(decl);
    out
}

type InitializerCaches = (
    Option<Rc<abc::structured::MethodBody>>,
    Option<CachedMethodRef>,
    bool,
    Option<Rc<abc::structured::MethodBody>>,
    Option<CachedMethodRef>,
);

/// Pre-converted class/instance initializer caches (Java
/// `convert()` prepass reuse).
#[expect(
    clippy::too_many_arguments,
    reason = "class conversion arity mirrors the upstream signature"
)]
pub(super) fn cached_initializers(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    class: &abc::structured::Class,
    instance: &abc::structured::Instance,
    is_interface: bool,
    script_index: i32,
    class_index: i32,
    swf_version: i32,
    fully_qualified_names: &[DottedChain],
    convert_data: &mut ConvertData,
) -> InitializerCaches {
    let cinit_rc = abc
        .bodies
        .iter()
        .find(|body| body.method == class.init_method)
        .map(|body| Rc::new(body.clone()));
    let cinit_cached = cinit_rc.as_ref().map(|body_rc| {
        let key = MethodCacheKey {
            method: class.init_method,
            class_index,
            script_index,
            is_static: true,
            initializer: TRAIT_CLASS_INITIALIZER,
        };
        crate::flash::abc::types::method_cache::cached_or_convert(convert_data, key, |cd| {
            let mut seen: HashSet<i32> = HashSet::new();
            let used = HashSet::new();
            let (items, local_reg_names) =
                crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                    abc,
                    abc_index,
                    body_rc,
                    swf_version,
                    script_index,
                    class_index,
                    cd,
                    vec![body_rc.clone()],
                    "",
                    fully_qualified_names,
                    true,
                    TRAIT_CLASS_INITIALIZER,
                    Some(Vec::new()),
                    &mut seen,
                    &used,
                );
            CachedMethod {
                body: items,
                seen_methods: seen,
                used_deobfuscations: used,
                local_reg_names,
            }
        })
    });
    let class_initializer_is_empty = cinit_cached
        .as_ref()
        .is_none_or(|cached| cached.body.stmts.iter().all(crate::ir::Stmt::is_empty_stmt));
    let iinit_rc = abc
        .bodies
        .iter()
        .find(|body| body.method == instance.init_method)
        .map(|body| Rc::new(body.clone()));
    let iinit_cached = if is_interface {
        None
    } else {
        iinit_rc.as_ref().map(|body_rc| {
            let key = MethodCacheKey {
                method: instance.init_method,
                class_index,
                script_index,
                is_static: false,
                initializer: TRAIT_INSTANCE_INITIALIZER,
            };
            crate::flash::abc::types::method_cache::cached_or_convert(convert_data, key, |cd| {
                let mut seen: HashSet<i32> = HashSet::new();
                let used = HashSet::new();
                let (items, local_reg_names) =
                    crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                        abc,
                        abc_index,
                        body_rc,
                        swf_version,
                        script_index,
                        class_index,
                        cd,
                        vec![body_rc.clone()],
                        "",
                        fully_qualified_names,
                        false,
                        TRAIT_INSTANCE_INITIALIZER,
                        Some(Vec::new()),
                        &mut seen,
                        &used,
                    );
                CachedMethod {
                    body: items,
                    seen_methods: seen,
                    used_deobfuscations: used,
                    local_reg_names,
                }
            })
        })
    };
    (
        cinit_rc,
        cinit_cached,
        class_initializer_is_empty,
        iinit_rc,
        iinit_cached,
    )
}

/// Constructor declaration tokens (Java instance
/// initializer block of `TraitClass.toString`).
#[expect(
    clippy::too_many_arguments,
    reason = "Java constructor arity mirrors the upstream signature"
)]
pub(super) fn constructor_tokens(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &abc::structured::Instance,
    iinit: Option<&Rc<abc::structured::MethodBody>>,
    cached: Option<&CachedMethodRef>,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    fully_qualified_names: &[DottedChain],
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
) -> Tokens {
    let ctor_name = pool.multiname_get_name(
        i32::try_from(instance.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    );
    let method = abc
        .methods
        .get(usize::try_from(instance.init_method).unwrap_or(usize::MAX));
    let params = method.map_or_else(Vec::new, |method| {
        owned_parameters(
            pool,
            abc,
            method,
            iinit.map(std::rc::Rc::as_ref),
            fully_qualified_names,
        )
    });
    let body = if let (Some(body_rc), Some(cached)) = (iinit, cached) {
        crate::flash::abc::types::method_body::method_body_tokens_full_with_names(
            abc,
            body_rc,
            &cached.body,
            swf_version,
            script_index,
            class_index,
            vec![body_rc.clone()],
            fully_qualified_names,
            &cached.seen_methods,
            &cached.used_deobfuscations,
            heuristic_local_names,
            deobfuscation_mode,
            cached.local_reg_names.clone(),
        )
    } else {
        Tokens::new()
    };
    let mut item = FunctionItem::new("public", &ctor_name, &[], None, &body);
    item.parameters = params;
    let mut out = Tokens::new();
    out.append(item);
    out
}

/// Ignored instance variable names (Java
/// `ignoredInstanceVariableNames` build).
pub(super) fn ignored_instance_variable_names(
    convert_data: &ConvertData,
    pool: &Avm2ConstantPool,
    traits: &[abc::structured::Trait],
) -> Vec<String> {
    use crate::flash::abc::types::convert_data::TraitKey;
    let mut names: Vec<String> = Vec::new();
    if convert_data.ignore_accessibility {
        for name in [
            "__setAccDict",
            "__setTabDict",
            "__lastFrameAcc",
            "__lastFrameTab",
        ] {
            names.push(String::from(name));
        }
    }
    for trait_ in traits {
        if convert_data
            .ignored_instance_traits
            .contains(&TraitKey::of(trait_))
        {
            names.push(pool.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &HashSet::new(),
                &[],
                false,
                true,
            ));
        }
    }
    names
}

/// Class/interface header tokens around `members`.
pub(super) fn class_header_decl(
    pool: &Avm2ConstantPool,
    instance: &abc::structured::Instance,
    is_interface: bool,
    fully_qualified_names: &[DottedChain],
    members: &Tokens,
) -> Tokens {
    let ns_index = pool.multiname_namespace_index(i32::try_from(instance.name).unwrap_or(0));
    let prefix_raw = if ns_index == 0 {
        ""
    } else {
        namespace_kind_to_prefix(pool.namespace_kind(ns_index)).unwrap_or("?")
    };
    let prefix = if prefix_raw == "private" {
        ""
    } else {
        prefix_raw
    };
    let mut header_mods = String::new();
    if !prefix.is_empty() {
        header_mods.push_str(prefix);
        header_mods.push(' ');
    }
    if instance.flags & 0x02 != 0 {
        header_mods.push_str("final ");
    }
    if !is_interface && instance.flags & 0x01 == 0 {
        header_mods.push_str("dynamic ");
    }
    let mut class_name = pool.multiname_get_name(
        i32::try_from(instance.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    );
    if instance.flags & 16 != 0 {
        class_name.push('!');
    }
    let extends = if instance.super_name > 0 {
        let parent = pool.multiname_get_name(
            i32::try_from(instance.super_name).unwrap_or(0),
            &HashSet::new(),
            fully_qualified_names,
            false,
            true,
        );
        (parent != "Object").then_some(parent)
    } else {
        None
    };
    let interfaces: Vec<String> = instance
        .interfaces
        .iter()
        .map(|idx| {
            pool.multiname_get_name(
                i32::try_from(*idx).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            )
        })
        .collect();
    let header_mods = header_mods.trim_end();
    if is_interface {
        let extends_refs: Vec<&str> = interfaces.iter().map(String::as_str).collect();
        InterfaceItem::tokens(header_mods, &class_name, &extends_refs, members)
    } else {
        let impl_refs: Vec<&str> = interfaces.iter().map(String::as_str).collect();
        ClassItem::tokens(
            header_mods,
            &class_name,
            extends.as_deref(),
            &impl_refs,
            members,
        )
    }
}
