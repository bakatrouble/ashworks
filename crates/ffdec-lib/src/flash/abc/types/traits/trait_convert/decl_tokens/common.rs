// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared declaration-token helpers (metadata, modifiers,
//! assigned values, new-function expressions).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::method_asm::method_param_specs;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::avm2_constant_pool::namespace_kind_to_prefix;
use crate::flash::abc::avm2::model::string_avm2_item::escape_action_script_string;
use crate::flash::abc::types::traits::trait_convert::get_metadata_table;
use crate::flash::abc::types::traits::trait_convert::value_kind::{
    is_namespace_value_kind, value_kind_as_string,
};

pub const METADATA_DEFINITION: &str = "__go_to_definition_help";
pub const METADATA_CTOR_DEFINITION: &str = "__go_to_ctor_definition_help";

/// Simple namespace kind of a trait name
/// multiname (0 when none).
fn simple_ns_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

/// Private-namespace adjustment (Java
/// `getModifiers` private branch): same-as-class
/// (or script-level) private resolves to
/// package-internal. API-versioned namespace
/// sets deferred to the plain index.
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
) -> Vec<crate::ir::As3Param> {
    method_param_specs(pool, abc, method, body, fqn)
        .into_iter()
        .map(|spec| crate::ir::As3Param {
            name: std::rc::Rc::from(spec.name.as_str()),
            ty: spec.ty.as_ref().map(|ty| std::rc::Rc::from(ty.as_str())),
            default: spec.default.as_ref().map(|d| std::rc::Rc::from(d.as_str())),
        })
        .collect()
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
