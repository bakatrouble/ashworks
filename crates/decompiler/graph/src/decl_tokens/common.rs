// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared declaration-token helpers (metadata, modifiers,
//! assigned values, new-function expressions).

use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::abc_indexing::AbcIndexing;
use crate::avm2_code::method_asm::method_param_specs;
use crate::avm2_constant_pool::Avm2ConstantPool;
use crate::avm2_constant_pool::namespace_kind_to_prefix;
use crate::value_kind::is_namespace_value_kind;
use ffdec_swf::dotted_chain::DottedChain;
use ffdec_swf::identifiers::print::print_identifier;
use ffdec_swf::identifiers::print::print_identifier_detached;
use ffdec_swf::identifiers::string_escape::escape_action_script_string;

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

/// Inputs of [`modifiers_string`].
pub struct ModifiersInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub pool: &'a Avm2ConstantPool,
    pub trait_: &'a Trait,
    pub is_static: bool,
    pub inside_interface: bool,
    pub class_index: i32,
    pub script_index: i32,
    /// SWF-wide index: a custom namespace declared in another
    /// ABC resolves through it (Java
    /// `getSwf().getAbcIndex().nsValueToName`).
    pub abc_index: Option<&'a AbcIndexing>,
}

/// Alias of a custom namespace declared in any ABC of the
/// SWF (Java `ABC.findScriptOrGlobalNamespace` falling back
/// to `AbcIndexing.nsValueToName`).
fn indexed_namespace_alias(
    pool: &Avm2ConstantPool,
    name_index: i32,
    nskind: i32,
    abc_index: Option<&AbcIndexing>,
) -> Option<String> {
    if nskind != 8 {
        return None;
    }
    let uri = pool.multiname_simple_namespace_name(name_index)?;
    let chain = abc_index?.ns_value_to_name(&uri.to_raw_string())?;
    (!chain.is_empty()).then(|| chain.get_last().to_string())
}

/// Modifiers text (trailing space, Java `getModifiers` core).
#[must_use]
pub fn modifiers_string(inputs: &ModifiersInputs<'_>) -> String {
    let ModifiersInputs {
        abc,
        pool,
        trait_,
        is_static,
        inside_interface,
        class_index,
        script_index,
        abc_index,
    } = *inputs;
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
    let dc_name = dc_name.or_else(|| indexed_namespace_alias(pool, name_index, nskind, abc_index));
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
            out.push_str(&print_identifier(None, &mut used, true, nsname, &[]));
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
        let args: Vec<Rc<str>> = data
            .iter()
            .map(|(key, value)| {
                let escaped = escape_action_script_string(value);
                let text = if key.is_empty() {
                    format!("\"{escaped}\"")
                } else {
                    let printed_key = print_identifier_detached(true, key);
                    format!("{printed_key}=\"{escaped}\"")
                };
                Rc::from(text.as_str())
            })
            .collect();
        let printed_name = print_identifier_detached(true, &name);
        out.push(crate::ir::As3Metadata {
            name: Rc::from(printed_name.as_str()),
            args,
        });
    }
    out
}

/// Fully-qualified names adjusted for one body (Java
/// `toString` adjustment: the body's own trait names are
/// removed; mirrors `method_body_tokens_with_names`).
#[must_use]
pub fn adjusted_fqn<S: std::hash::BuildHasher + Clone>(
    abc: &Rc<Abc>,
    base: &[DottedChain],
    body_traits: &[Trait],
    used_deobfuscations: &std::collections::HashSet<String, S>,
) -> Vec<DottedChain> {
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
        let chain = DottedChain::parse_with_suffix(Some(&name));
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
    fqn: &[DottedChain],
) -> Vec<crate::ir::As3Param> {
    method_param_specs(pool, abc, method, body, fqn)
        .into_iter()
        .map(|spec| crate::ir::As3Param {
            name: Rc::from(spec.name.as_str()),
            ty: spec.ty.as_ref().map(|ty| Rc::from(ty.as_str())),
            default: spec.default.as_ref().map(|d| Rc::from(d.as_str())),
        })
        .collect()
}

/// Metadata table (Java `getMetaDataTable`
/// without the SkinPart synthesis).
#[must_use]
pub fn get_metadata_table(
    abc: &Abc,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
) -> Vec<(String, Vec<(String, String)>)> {
    let mut result: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let Some(metadata) = &trait_.metadata else {
        return result;
    };
    for index in metadata {
        let Some(entry) = abc
            .metadata
            .get(usize::try_from(*index).unwrap_or(usize::MAX))
        else {
            continue;
        };
        let name = pool.get_string(i32::try_from(entry.name).unwrap_or(0));
        let mut data: Vec<(String, String)> = Vec::new();
        for (key_index, value_index) in entry.keys.iter().zip(entry.values.iter()) {
            data.push((
                pool.get_string(i32::try_from(*key_index).unwrap_or(0)),
                pool.get_string(i32::try_from(*value_index).unwrap_or(0)),
            ));
        }
        result.push((name, data));
    }
    result
}
