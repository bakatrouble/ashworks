// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared declaration-token helpers (metadata, modifiers,
//! assigned values, new-function expressions).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use abc::structured::{Abc, Trait};
use genco::quote;
use genco_as3::Tokens;
use genco_as3::helpers::{FunctionItem, FunctionKind, MetadataItem, OwnedParameter};

use crate::flash::abc::avm2::avm2_code::method_asm::{method_param_specs, return_type_raw};
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_constant_pool::namespace_kind_to_prefix;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::assigned_value::AssignedValue;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::get_metadata_table;
use crate::flash::abc::types::traits::trait_convert::value_kind::{
    is_namespace_value_kind, value_kind_as_string,
};
use crate::graph::model::local_data::LocalData;
use crate::ir::convert::{ConvertCtx, convert_expr};
use crate::ir::names::PrintCtx;
use crate::ir::tokens::expr_tokens;

use super::super::namespaces::GeneratedNamespaces;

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
                let key: &str = key;
                let escaped = escape_action_script_string(value);
                if key.is_empty() {
                    quote!("\"" $(&escaped) "\"")
                } else {
                    quote!($key "=\"" $(&escaped) "\"")
                }
            })
            .collect();
        out = MetadataItem::tokens(&name, &args, &out);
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
#[allow(
    clippy::too_many_arguments,
    reason = "Java getModifiers arity mirrors the upstream signature"
)]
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
            out.push_str(nsname);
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

/// Parenthesized/param signature pieces for a function declaration.
#[must_use]
pub fn owned_parameters(
    pool: &Avm2ConstantPool,
    abc: &Rc<Abc>,
    method: &abc::structured::Method,
    body: Option<&abc::structured::MethodBody>,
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
#[allow(
    clippy::too_many_arguments,
    reason = "Java NewFunction append arity mirrors the upstream signature"
)]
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

/// Prints an assigned initializer value to tokens (Java
/// `getValueStr` assigned branch). `NewFunction` assigned values use
/// the declaration token tree directly; expressions go through the
/// closed IR converter.
#[allow(
    clippy::too_many_arguments,
    reason = "Java setter assignment arity mirrors the upstream signature"
)]
pub fn assigned_value_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    assignment: &AssignedValue,
    swf_version: i32,
    class_index: i32,
    script_index: i32,
    fully_qualified_names: &[crate::graph::dotted_chain::DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let body_rc = abc
        .bodies
        .iter()
        .find(|body| body.method == assignment.method.cast_unsigned())
        .map(|body| Rc::new(body.clone()));
    let call_stack: Vec<Rc<abc::structured::MethodBody>> = body_rc.into_iter().collect();
    let mut local_data = LocalData::create(
        call_stack,
        abc,
        HashMap::new(),
        fully_qualified_names.to_vec(),
        HashSet::new(),
        swf_version,
        HashSet::new(),
        class_index,
        script_index,
    );
    local_data.abc_index = Some(Rc::new(abc_index.clone()));
    if let Some(new_fn) = assignment
        .value
        .as_any()
        .downcast_ref::<NewFunctionAvm2Item>()
    {
        return new_function_tokens(new_fn, &local_data, Some(abc_index));
    }
    let mut ctx = ConvertCtx::new(&local_data, crate::ir::Dialect::As3);
    ctx.budget = Some(crate::ir::convert::PROD_CONVERSION_BUDGET);
    ctx.computed_limit = Some(crate::ir::convert::size::COMPUTED_LIMIT);
    ctx.gen_ns.clone_from(&generated.clone().into_map());
    let converted = convert_expr(&mut ctx, assignment.value.as_ref());
    generated.extend(&ctx.gen_ns);
    let print_ctx = PrintCtx::from_local_data(&local_data, crate::ir::Dialect::As3);
    expr_tokens(&print_ctx, &converted)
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
