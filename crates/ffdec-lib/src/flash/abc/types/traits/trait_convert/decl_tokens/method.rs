// SPDX-License-Identifier: LGPL-3.0-or-later
//! Method/function trait declaration tokens (Java
//! `TraitMethodGetterSetter` / `TraitFunction`).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, MethodBody, Trait};
use genco_as3::Tokens;
use genco_as3::helpers::{FunctionItem, FunctionKind, SignatureItem};

use crate::flash::abc::avm2::avm2_code::method_asm::return_type_raw;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::dotted_chain::DottedChain;

use super::super::namespaces::GeneratedNamespaces;
use super::common::{modifiers_string, owned_parameters, wrap_metadata};

const CLASS_INTERFACE: u8 = 0x04;
const FLAG_NATIVE: u8 = 0x20;

fn find_body(abc: &Rc<Abc>, method_index: u32) -> Option<Rc<MethodBody>> {
    abc.bodies
        .iter()
        .find(|body| body.method == method_index)
        .map(|body| Rc::new(body.clone()))
}

fn is_interface_class(abc: &Abc, class_index: i32) -> bool {
    if class_index < 0 {
        return false;
    }
    abc.instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
        .is_some_and(|instance| instance.flags & CLASS_INTERFACE != 0)
}

fn plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}

/// Method body tokens with cache reuse and prepass conversion
/// (Java `TraitMethodGetterSetter` body part). `None` when the
/// method has no body.
#[expect(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
pub fn method_trait_body_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
) -> Option<Tokens> {
    let key = crate::flash::abc::types::method_cache::MethodCacheKey {
        method: trait_.method_info(),
        class_index,
        script_index,
        is_static,
        initializer: 0,
    };
    if let Some(rendered) = convert_data.rendered_method(&key) {
        if convert_data.prepass {
            return Some(Tokens::new());
        }
        return Some(rendered.as_ref().clone());
    }
    let body_rc = find_body(abc, trait_.method_info())?;
    let cached = if let Some(cached) = convert_data.cached_method(&key) {
        cached
    } else {
        let body = (*body_rc).clone();
        let mut seen_methods: HashSet<i32> = HashSet::new();
        let used_deobfuscations: HashSet<String> = HashSet::new();
        let (items, local_reg_names) =
            crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                abc,
                abc_index,
                &body,
                swf_version,
                script_index,
                class_index,
                convert_data,
                vec![body_rc.clone()],
                "",
                fully_qualified_names,
                is_static,
                0,
                Some(Vec::new()),
                &mut seen_methods,
                &used_deobfuscations,
            );
        convert_data.store_method(
            key,
            crate::flash::abc::types::method_cache::CachedMethod {
                body: items,
                seen_methods,
                used_deobfuscations,
                local_reg_names,
            },
        )
    };
    if convert_data.prepass {
        return Some(Tokens::new());
    }
    let body = (*body_rc).clone();
    Some(
        crate::flash::abc::types::method_body::to_source::method_body_tokens_full_with_names(
            abc,
            &body,
            &cached.body,
            swf_version,
            script_index,
            class_index,
            vec![body_rc],
            fully_qualified_names,
            &cached.seen_methods,
            &cached.used_deobfuscations,
            convert_data.heuristic_local_names,
            convert_data.deobfuscation_mode,
            cached.local_reg_names.clone(),
        ),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Java toStringHeader arity mirrors the upstream signature"
)]
fn signature_parts(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
    is_static: bool,
    inside_interface: bool,
    class_index: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
    add_kind: &str,
    native_first: bool,
) -> (
    String,
    String,
    Vec<genco_as3::helpers::OwnedParameter>,
    Option<String>,
    bool,
) {
    let method = abc
        .methods
        .get(usize::try_from(trait_.method_info()).unwrap_or(usize::MAX));
    let body_ref = find_body(abc, trait_.method_info());
    let is_native = method.is_some_and(|m| m.flags & FLAG_NATIVE != 0);
    let base = modifiers_string(
        abc,
        pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
    );
    let mut modifiers = String::new();
    if native_first && body_ref.is_none() {
        modifiers.push_str("native ");
    }
    modifiers.push_str(&base);
    if !native_first && is_native {
        modifiers.push_str("native ");
    }
    let name = if trait_.tag() == 5 {
        pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            &HashSet::new(),
            fully_qualified_names,
            false,
            true,
        )
    } else {
        plain_name(pool, trait_)
    };
    let (params, return_type) = if let Some(method) = method {
        let params = owned_parameters(
            pool,
            abc,
            method,
            body_ref.as_deref(),
            fully_qualified_names,
        );
        let ret = Some(return_type_raw(pool, method, fully_qualified_names));
        (params, ret)
    } else {
        (Vec::new(), None)
    };
    (
        modifiers.trim_end().to_owned(),
        format!("{add_kind}{name}"),
        params,
        return_type,
        body_ref.is_some(),
    )
}

/// Method/getter/setter trait declaration tokens.
#[expect(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
#[must_use]
pub fn method_trait_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let _ = generated;
    let pool = Avm2ConstantPool::new(abc.clone());
    let add_kind = match trait_.tag() {
        2 => "get ",
        3 => "set ",
        _ => "",
    };
    let (modifiers, name, parameters, return_type, has_body) = signature_parts(
        abc,
        &pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        fully_qualified_names,
        add_kind,
        false,
    );
    let body = if is_interface_class(abc, class_index) || !has_body {
        None
    } else {
        Some(
            method_trait_body_tokens(
                abc,
                abc_index,
                trait_,
                convert_data,
                swf_version,
                is_static,
                class_index,
                script_index,
                fully_qualified_names,
            )
            .unwrap_or_default(),
        )
    };
    let decl = match body {
        None => {
            let sig = SignatureItem {
                modifiers,
                name,
                parameters,
                return_type,
            };
            let mut t = Tokens::new();
            t.append(sig);
            t
        }
        Some(body) => {
            let kind = match trait_.tag() {
                2 => FunctionKind::Getter,
                3 => FunctionKind::Setter,
                _ => FunctionKind::Function,
            };
            let func_name = match kind {
                FunctionKind::Getter => name.strip_prefix("get ").unwrap_or(&name),
                FunctionKind::Setter => name.strip_prefix("set ").unwrap_or(&name),
                FunctionKind::Function => &name,
            };
            let mut item = FunctionItem::new(
                modifiers.as_str(),
                func_name,
                &[],
                return_type.as_deref(),
                &body,
            );
            item.parameters = parameters;
            item.kind = kind;
            let mut t = Tokens::new();
            t.append(item);
            t
        }
    };
    wrap_metadata(abc, &pool, trait_, decl)
}

/// Function trait declaration tokens.
#[expect(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
#[must_use]
pub fn function_trait_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let _ = generated;
    let pool = Avm2ConstantPool::new(abc.clone());
    let (modifiers, name, parameters, return_type, _) = signature_parts(
        abc,
        &pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        fully_qualified_names,
        "",
        true,
    );
    let body = method_trait_body_tokens(
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        is_static,
        class_index,
        script_index,
        fully_qualified_names,
    )
    .unwrap_or_default();
    let mut item = FunctionItem::new(
        modifiers.as_str(),
        &name,
        &[],
        return_type.as_deref(),
        &body,
    );
    item.parameters = parameters;
    let mut decl = Tokens::new();
    decl.append(item);
    wrap_metadata(abc, &pool, trait_, decl)
}
