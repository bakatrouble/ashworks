// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class initializer cache and constructor/header
//! conversion (split from `decl_tokens::class` for the
//! layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::{Avm2ConstantPool, namespace_kind_to_prefix};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_cache::{CachedMethod, CachedMethodRef, MethodCacheKey};
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::ir::{As3MethodBody, As3MethodKind, Stmt};

use super::common::{adjusted_fqn, as3_params, owned_parameters};
use super::shadow::{inherited_shadow_names, shadow_reinsert_stmts};

type InitializerCaches = (
    Option<Rc<ash_abc_core::structured::MethodBody>>,
    Option<CachedMethodRef>,
    bool,
    Option<Rc<ash_abc_core::structured::MethodBody>>,
    Option<CachedMethodRef>,
);

/// Pre-converted class/instance initializer caches (Java
/// `convert()` prepass reuse).
#[allow(
    clippy::too_many_arguments,
    reason = "class conversion arity mirrors the upstream signature"
)]
pub(super) fn cached_initializers(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    class: &ash_abc_core::structured::Class,
    instance: &ash_abc_core::structured::Instance,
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
                    Some(class.traits.clone()),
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
        .is_none_or(|cached| cached.body.stmts.iter().all(Stmt::is_empty_stmt));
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
                        Some(instance.traits.clone()),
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

/// As3MethodBody from a cached initializer conversion.
pub(super) fn initializer_body(
    abc: &Rc<Abc>,
    body_rc: &Rc<ash_abc_core::structured::MethodBody>,
    cached: &CachedMethodRef,
    fully_qualified_names: &[DottedChain],
) -> As3MethodBody {
    As3MethodBody {
        fully_qualified_names: adjusted_fqn(
            abc,
            fully_qualified_names,
            &body_rc.traits,
            &cached.used_deobfuscations,
        ),
        reg_names: cached.local_reg_names.clone(),
        used_deobfuscations: cached.used_deobfuscations.clone(),
        body: cached.body.clone(),
        rendered: None,
    }
}

/// Constructor declaration statement (Java instance
/// initializer block of `TraitClass.toString`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java constructor arity mirrors the upstream signature"
)]
pub(super) fn constructor_stmt(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &ash_abc_core::structured::Instance,
    iinit: Option<&Rc<ash_abc_core::structured::MethodBody>>,
    cached: Option<&CachedMethodRef>,
    convert_data: &ConvertData,
    fully_qualified_names: &[DottedChain],
) -> Stmt {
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
        as3_params(owned_parameters(
            pool,
            abc,
            method,
            iinit.map(std::rc::Rc::as_ref),
            fully_qualified_names,
        ))
    });
    let mut body = if let (Some(body_rc), Some(cached)) = (iinit, cached) {
        initializer_body(abc, body_rc, cached, fully_qualified_names)
    } else {
        As3MethodBody::empty()
    };
    // Shadowed traits (see `inherited_shadow_names`) emit no
    // declaration, so a promoted subclass initializer would be
    // lost; reinsert its original assignment statement right
    // after the `super()` call (the base constructor runs first
    // and writes the inherited slot, then the subclass
    // assignment overwrites it, as in the ABC).
    {
        let reinserts = shadow_reinsert_stmts(abc, instance, convert_data, pool);
        super::shadow::insert_after_super_call(&mut body.body.stmts, reinserts);
    }
    Stmt::As3Method {
        modifiers: Rc::from("public"),
        name: Rc::from(ctor_name.as_str()),
        kind: As3MethodKind::Function,
        parameters: params,
        return_type: None,
        body: Some(Box::new(body)),
        metadata: Vec::new(),
    }
}

/// Ignored instance variable names (Java
/// `ignoredInstanceVariableNames` build).
pub(super) fn ignored_instance_variable_names(
    abc: &Abc,
    instance: &ash_abc_core::structured::Instance,
    convert_data: &ConvertData,
    pool: &Avm2ConstantPool,
    traits: &[ash_abc_core::structured::Trait],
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
    names.extend(inherited_shadow_names(abc, instance, pool));
    names
}

/// Class/interface header pieces (modifiers, name,
/// extends, interfaces) resolved from the instance.
pub(super) fn class_header_parts(
    pool: &Avm2ConstantPool,
    instance: &ash_abc_core::structured::Instance,
    is_interface: bool,
    fully_qualified_names: &[DottedChain],
) -> (String, String, Option<String>, Vec<String>) {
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
    (
        header_mods.trim_end().to_owned(),
        class_name,
        extends,
        interfaces,
    )
}
