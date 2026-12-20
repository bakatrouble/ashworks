// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared declaration-token helpers (metadata, modifiers,
//! assigned values, new-function expressions).

use crate::graph::item_tokens::ItemTokens;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};
use genco::quote;
use genco_lang_as3::Tokens;
use genco_lang_as3::{FunctionItem, FunctionKind, MetadataItem, OwnedParameter};

use crate::flash::abc::avm2::avm2_code::method_asm::{method_param_specs, return_type_raw};
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_constant_pool::namespace_kind_to_prefix;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::get_metadata_table;
use crate::flash::abc::types::traits::trait_convert::value_kind::{
    is_namespace_value_kind, value_kind_as_string,
};
use crate::graph::model::local_data::LocalData;

pub const METADATA_DEFINITION: &str = "__go_to_definition_help";
pub const METADATA_CTOR_DEFINITION: &str = "__go_to_ctor_definition_help";

/// Wraps `decl` in metadata items (Java `getMetaData`,
/// excluding definition helpers).
#[must_use]
pub fn wrap_metadata(abc: &Abc, pool: &Avm2ConstantPool, trait_: &Trait, decl: Tokens) -> Tokens {
    let mut out = decl;
    let entries = get_metadata_table(abc, pool, trait_);
    for (name, data) in entries.into_iter().rev() {
        if name == METADATA_DEFINITION || name == METADATA_CTOR_DEFINITION {
            continue;
        }
        let args: Vec<Tokens> = data
            .iter()
            .map(|(key, value)| {
                // Java getMetaData (Trait.java:640-654):
                // name/keys print via `printIdentifier`,
                // then `="escaped"`.
                let escaped = escape_action_script_string(value);
                if key.is_empty() {
                    ItemTokens::literal_as3(&format!("\"{escaped}\"")).into_as3()
                } else {
                    let printed_key =
                        crate::flash::identifiers_deobfuscation::print::print_identifier_detached(
                            true, key,
                        );
                    ItemTokens::literal_as3(&format!("{printed_key}=\"{escaped}\"")).into_as3()
                }
            })
            .collect();
        let printed_name =
            crate::flash::identifiers_deobfuscation::print::print_identifier_detached(true, &name);
        out = MetadataItem::tokens(&printed_name, &args, &out);
    }
    out
}

fn simple_ns_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

fn resolve_private_kind(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
    kind: i32,
    class_index: i32,
) -> i32 {
    if kind != 5 {
        return kind;
    }
    if class_index == -1 {
        return 23;
    }
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let Some(instance) = abc
        .instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
    else {
        return kind;
    };
    let class_ns = pool.multiname_namespace_index(i32::try_from(instance.name).unwrap_or(0));
    if class_ns == pool.multiname_namespace_index(name_index) {
        23
    } else {
        kind
    }
}

/// Modifiers text (trailing space, Java `getModifiers` core).
#[must_use]
pub fn modifiers_string(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
    is_static: bool,
    inside_interface: bool,
    class_index: i32,
    script_index: i32,
) -> String {
    let mut out = String::new();
    if trait_.is_final() && !is_static {
        out.push_str("final ");
    }
    if trait_.is_override() {
        out.push_str("override ");
    }
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let dc = pool.find_custom_ns_of_multiname(name_index, class_index, script_index);
    let dc_name = dc.as_ref().and_then(|chain| {
        if chain.is_empty() {
            None
        } else {
            Some(chain.get_last().to_string())
        }
    });
    let nskind = simple_ns_kind(pool, trait_);
    if inside_interface {
        // no namespace identifier
    } else if nskind == 8 && dc_name.is_none() {
        out.push_str("§§namespace(\"");
        if let Some(simple) = pool.multiname_simple_namespace_name(name_index) {
            out.push_str(&escape_action_script_string(&simple.to_raw_string()));
        }
        out.push_str("\") ");
    } else if let Some(nsname) = &dc_name {
        if !nsname.is_empty() {
            // Java getModifiers (Trait.java:744):
            // the custom-namespace alias prints via
            // `printIdentifier`.
            let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
            out.push_str(
                &crate::flash::identifiers_deobfuscation::print::print_identifier(
                    None,
                    &mut used,
                    true,
                    nsname,
                    &[],
                ),
            );
            out.push(' ');
        }
    } else if nskind != 0 {
        let kind = resolve_private_kind(abc, pool, trait_, nskind, class_index);
        if !(class_index == -1 && kind == 23)
            && let Some(prefix) = namespace_kind_to_prefix(kind)
            && !prefix.is_empty()
        {
            out.push_str(prefix);
            out.push(' ');
        }
    }
    if is_static
        && class_index > -1
        && !(trait_.tag() == 0 && is_namespace_value_kind(trait_.value_kind))
    {
        out.push_str("static ");
    }
    out
}

/// Resolved metadata entries for a trait declaration
/// (definition helpers excluded; Java `getMetaData`).
#[must_use]
pub fn metadata_entries(
    abc: &Abc,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
) -> Vec<crate::ir::As3Metadata> {
    let mut out = Vec::new();
    for (name, data) in get_metadata_table(abc, pool, trait_) {
        if name == METADATA_DEFINITION || name == METADATA_CTOR_DEFINITION {
            continue;
        }
        let args: Vec<std::rc::Rc<str>> = data
            .iter()
            .map(|(key, value)| {
                let escaped = escape_action_script_string(value);
                let text = if key.is_empty() {
                    format!("\"{escaped}\"")
                } else {
                    let printed_key =
                        crate::flash::identifiers_deobfuscation::print::print_identifier_detached(
                            true, key,
                        );
                    format!("{printed_key}=\"{escaped}\"")
                };
                std::rc::Rc::from(text.as_str())
            })
            .collect();
        let printed_name =
            crate::flash::identifiers_deobfuscation::print::print_identifier_detached(true, &name);
        out.push(crate::ir::As3Metadata {
            name: std::rc::Rc::from(printed_name.as_str()),
            args,
        });
    }
    out
}

/// Converts owned parameters to IR declaration parameters.
#[must_use]
pub fn as3_params(parameters: Vec<OwnedParameter>) -> Vec<crate::ir::As3Param> {
    parameters
        .into_iter()
        .map(|param| crate::ir::As3Param {
            name: std::rc::Rc::from(param.name.as_str()),
            ty: param.ty.as_ref().map(|ty| std::rc::Rc::from(ty.as_str())),
            default: param
                .default
                .as_ref()
                .map(|default| std::rc::Rc::from(default.as_str())),
        })
        .collect()
}

/// Fully-qualified names adjusted for one body (Java
/// `toString` adjustment: the body's own trait names are
/// removed; mirrors `method_body_tokens_with_names`).
#[must_use]
#[expect(
    clippy::implicit_hasher,
    reason = "callers pass the conversion used-set (Java HashSet<String>)"
)]
pub fn adjusted_fqn(
    abc: &Rc<Abc>,
    base: &[crate::graph::dotted_chain::DottedChain],
    body_traits: &[Trait],
    used_deobfuscations: &std::collections::HashSet<String>,
) -> Vec<crate::graph::dotted_chain::DottedChain> {
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut out = base.to_vec();
    for trait_ in body_traits {
        let name = pool.multiname_get_name(
            i32::try_from(trait_.name).unwrap_or(0),
            used_deobfuscations,
            &[],
            false,
            true,
        );
        let chain = crate::graph::dotted_chain::DottedChain::parse_with_suffix(Some(&name));
        out.retain(|existing| *existing != chain);
    }
    out
}

/// Parenthesized/param signature pieces for a function declaration.
#[must_use]
pub fn owned_parameters(
    pool: &Avm2ConstantPool,
    abc: &Rc<Abc>,
    method: &ash_abc_core::structured::Method,
    body: Option<&ash_abc_core::structured::MethodBody>,
    fqn: &[crate::graph::dotted_chain::DottedChain],
) -> Vec<OwnedParameter> {
    method_param_specs(pool, abc, method, body, fqn)
        .into_iter()
        .map(|spec| OwnedParameter {
            name: spec.name,
            ty: spec.ty,
            default: spec.default,
        })
        .collect()
}

/// Renders a new-function assigned value as a `FunctionItem` token
/// tree (Java `NewFunctionAVM2Item.appendTo`).
#[must_use]
pub fn new_function_tokens(
    item: &NewFunctionAvm2Item,
    local_data: &LocalData,
    abc_index: Option<&AbcIndexing>,
) -> Tokens {
    if local_data.seen_methods.contains(&item.method_index) {
        let id = item.method_index.to_string();
        return quote!("undefined /* recursive function reference (id=" $(&id) ") */");
    }
    let body_index = item
        .abc
        .bodies
        .iter()
        .position(|b| b.method == item.method_index.cast_unsigned());
    let body_rc = body_index.map(|pos| Rc::new(item.abc.bodies[pos].clone()));
    let method = item
        .abc
        .methods
        .get(usize::try_from(item.method_index).unwrap_or(usize::MAX));
    let pool = Avm2ConstantPool::new(item.abc.clone());
    let parameters = if let (Some(method), Some(body)) = (method, body_rc.as_deref()) {
        owned_parameters(
            &pool,
            &item.abc,
            method,
            Some(body),
            &local_data.fully_qualified_names,
        )
    } else {
        Vec::new()
    };
    let return_type = method.map(|m| return_type_raw(&pool, m, &local_data.fully_qualified_names));
    let body = if let (Some(method), Some(body_rc)) = (method, &body_rc) {
        let _ = method;
        let empty_index;
        let indexing = if let Some(index) = &local_data.abc_index {
            index.as_ref()
        } else if let Some(index) = abc_index {
            index
        } else {
            empty_index = AbcIndexing::new();
            &empty_index
        };
        let mut seen = local_data.seen_methods.clone();
        let mut call_stack = local_data.call_stack.clone();
        call_stack.push(body_rc.clone());
        let path = format!("{}/inner", item.path);
        let mut inner_convert_data = ConvertData::new();
        inner_convert_data.heuristic_local_names = local_data.heuristic_local_names;
        inner_convert_data.deobfuscation_mode = local_data.deobfuscation_mode;
        let items = crate::flash::abc::types::method_body::convert_method_body_items(
            &item.abc,
            indexing,
            body_rc,
            local_data.swf_version,
            item.script_index,
            item.class_index,
            &mut inner_convert_data,
            call_stack.clone(),
            &path,
            &local_data.fully_qualified_names,
            item.is_static,
            0,
            None,
            &mut seen,
            &local_data.used_deobfuscations,
        );
        crate::flash::abc::types::method_body::to_source::method_body_tokens_full(
            &item.abc,
            body_rc,
            &items,
            local_data.swf_version,
            item.script_index,
            local_data.class_index,
            call_stack,
            &local_data.fully_qualified_names,
            &seen,
            &local_data.used_deobfuscations,
            local_data.heuristic_local_names,
            local_data.deobfuscation_mode,
        )
    } else {
        Tokens::new()
    };
    let mut function =
        FunctionItem::new("", &item.function_name, &[], return_type.as_deref(), &body);
    function.parameters = parameters;
    function.kind = FunctionKind::Function;
    let mut result = Tokens::new();
    result.append(function);
    result
}

/// Value-kind literal token text (Java `valueKindAsString`).
#[must_use]
pub fn constant_value_text(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    value_index: u32,
    kind: u8,
) -> String {
    value_kind_as_string(pool, abc, value_index, kind)
}
