//! Per-trait harvests for the catalog: signatures, member info,
//! member details, class metadata, and the flex-swc declared-
//! member/return facts. Rules replicate the historical readers
//! (compiler-core `abc_parse`/`abc_meta`/`abc_sig` and flex-swc
//! `member_data`/`harvest`) exactly; see the module docs there
//! for the Java citations, preserved at each rule below.

use super::qname::{multiname_qname, pool_str};
use super::{CatalogMember, CatalogMemberDetail, NamespaceFact, NsKindFact};
use crate::constant_pool::{
    C_NULL, C_PACKAGE_INTERNAL_NS, C_PACKAGE_NS, C_PRIVATE_NS, C_PROTECTED_NS,
    C_STATIC_PROTECTED_NS, ConstantPool, Multiname,
};
use crate::model::{Abc, Method, MultinameIdx, NsIdx, Trait, TraitTag};

// MethodInfo flags: NEED_REST (0x04) marks a rest/`arguments`
// parameter (SET_REST 0x10 is the distinct trailing-rest shape;
// the historical `trait_sig_types` keyed on NEED_REST).
const METHOD_NEED_REST: u8 = 0x04;

pub(crate) fn meta_entry<'a>(abc: &'a Abc, t: &Trait) -> Vec<&'a crate::model::Metadata> {
    t.metadata
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter_map(|idx| abc.metadata.get(idx.get()))
        .collect()
}

pub(crate) fn md_item(
    pool: &ConstantPool,
    md: &crate::model::Metadata,
    key: &str,
) -> Option<String> {
    md.keys
        .iter()
        .zip(&md.values)
        .find(|(k, _)| pool_str(pool, **k).as_deref() == Some(key))
        .and_then(|(_, v)| pool_str(pool, *v))
}

pub(crate) fn md_positional(pool: &ConstantPool, md: &crate::model::Metadata) -> Vec<String> {
    md.keys
        .iter()
        .zip(&md.values)
        .filter(|(k, _)| pool_str(pool, **k).is_none_or(|key| key.is_empty()))
        .filter_map(|(_, v)| pool_str(pool, *v))
        .collect()
}

/// `[Bindable]` change events of one trait (Java `addBindables`:
/// `event=` attr or single positional, else `propertyChange`;
/// `style=true` contributes none), deduped in encounter order.
pub(crate) fn bindable_events_of(pool: &ConstantPool, abc: &Abc, t: &Trait) -> Vec<(String, bool)> {
    let mut events: Vec<(String, bool)> = Vec::new();
    for md in meta_entry(abc, t) {
        let name = pool_str(pool, md.name);
        if name.as_deref() != Some("Bindable") {
            continue;
        }
        if md_item(pool, md, "style").as_deref() == Some("true") {
            continue;
        }
        let event = md_item(pool, md, "event").or_else(|| {
            let positional = md_positional(pool, md);
            match positional.as_slice() {
                [only] if only != "Bindable" => Some(only.clone()),
                _ => None,
            }
        });
        let event = (event.unwrap_or_else(|| "propertyChange".to_string()), true);
        if !events.contains(&event) {
            events.push(event);
        }
    }
    events
}

fn method_return(pool: &ConstantPool, abc: &Abc, idx: u32) -> Option<String> {
    let m = abc.methods.get(idx as usize)?;
    multiname_qname(pool, m.return_type)
}

fn method_first_param(pool: &ConstantPool, abc: &Abc, idx: u32) -> Option<String> {
    let m = abc.methods.get(idx as usize)?;
    multiname_qname(pool, *m.params.first()?)
}

/// One trait folded into a catalogued member (before name merge).
pub(crate) fn member_info(
    pool: &ConstantPool,
    abc: &Abc,
    name: String,
    t: &Trait,
    is_static: bool,
) -> CatalogMember {
    let mut info = CatalogMember {
        name,
        is_static,
        is_const: t.tag() == Some(TraitTag::Const),
        ..CatalogMember::default()
    };
    match t.tag() {
        Some(TraitTag::Slot | TraitTag::Const) => {
            info.type_name = t.type_name().and_then(|idx| multiname_qname(pool, idx));
            info.writable = t.tag() == Some(TraitTag::Slot);
        }
        Some(TraitTag::Getter) => {
            info.is_getter = true;
            if let Some(m) = t.method_idx() {
                info.type_name = method_return(pool, abc, m.raw());
            }
        }
        Some(TraitTag::Setter) => {
            info.is_setter = true;
            if let Some(m) = t.method_idx() {
                info.type_name = method_first_param(pool, abc, m.raw());
            }
            info.writable = true;
        }
        Some(TraitTag::Method | TraitTag::Function) => {
            info.is_method = true;
            if let Some(m) = t.method_idx() {
                info.type_name = method_return(pool, abc, m.raw());
            }
        }
        Some(TraitTag::Class) => {
            info.is_method = true;
        }
        None => {}
    }
    for md in meta_entry(abc, t) {
        let Some(name) = pool_str(pool, md.name) else {
            continue;
        };
        match name.as_str() {
            "PercentProxy" => {
                info.percent_proxy = true;
                if info.percent_proxy_name.is_none() {
                    // Java `TypeTable.getPercentProxy` reads `getValue(0)`.
                    info.percent_proxy_name = md_positional(pool, md).into_iter().next();
                }
            }
            "Inspectable" if info.format.is_none() => {
                info.format = md_item(pool, md, "format");
            }
            "ArrayElementType" if info.array_element_type.is_none() => {
                info.array_element_type = md_positional(pool, md)
                    .into_iter()
                    .next()
                    .map(|v| v.replace(':', "."));
            }
            "InstanceType" if info.instance_type.is_none() => {
                info.instance_type = md_positional(pool, md)
                    .into_iter()
                    .next()
                    .map(|v| v.replace(':', "."));
            }
            "Bindable" if md_item(pool, md, "style").as_deref() == Some("true") => {
                info.bindable_style = true;
            }
            _ => {}
        }
    }
    info.bindable = meta_entry(abc, t)
        .iter()
        .any(|md| pool_str(pool, md.name).as_deref() == Some("Bindable"));
    info.bindable_events = bindable_events_of(pool, abc, t);
    info
}

/// Merge a same-name trait into the accumulated entry
/// (getter/setter pairs): the pair is writable, preferring the
/// getter's type. Flag unions match the historical harvest
/// (note `is_method` is not unioned).
pub(crate) fn merge_member(into: &mut CatalogMember, other: &CatalogMember) {
    if other.writable {
        into.writable = true;
    }
    if into.type_name.is_none() {
        into.type_name.clone_from(&other.type_name);
    }
    if other.percent_proxy {
        into.percent_proxy = true;
    }
    if into.percent_proxy_name.is_none() {
        into.percent_proxy_name
            .clone_from(&other.percent_proxy_name);
    }
    if into.format.is_none() {
        into.format.clone_from(&other.format);
    }
    if into.instance_type.is_none() {
        into.instance_type.clone_from(&other.instance_type);
    }
    if into.array_element_type.is_none() {
        into.array_element_type
            .clone_from(&other.array_element_type);
    }
    if other.bindable {
        into.bindable = true;
    }
    into.is_const |= other.is_const;
    into.is_static |= other.is_static;
    into.is_getter |= other.is_getter;
    into.is_setter |= other.is_setter;
    into.bindable_style |= other.bindable_style;
    for event in &other.bindable_events {
        if !into.bindable_events.contains(event) {
            into.bindable_events.push(event.clone());
        }
    }
}

/// Parameter/value types for one trait, from its ABC method or
/// slot type: printed dotted forms, `*` for any/rest, `?` prefix
/// for params with defaults, `...` for the rest parameter.
pub(crate) fn trait_sig_types(
    pool: &ConstantPool,
    abc: &Abc,
    t: &Trait,
) -> (Vec<String>, Option<String>, bool) {
    fn method_sig(pool: &ConstantPool, method: &Method) -> (Vec<String>, Option<String>) {
        let rest = method.flags & METHOD_NEED_REST != 0;
        let n = method.params.len();
        if rest && n == 0 {
            return (
                vec!["...".to_string()],
                multiname_qname(pool, method.return_type),
            );
        }
        let defaulted_from = if method.flags & 0x08 != 0 && !method.optional.is_empty() {
            n.saturating_sub(method.optional.len())
        } else {
            usize::MAX
        };
        let params = method
            .params
            .iter()
            .enumerate()
            .map(|(at, param)| {
                if rest && at + 1 == n {
                    "...".to_string()
                } else {
                    let ty = multiname_qname(pool, *param).unwrap_or_else(|| "*".to_string());
                    if at >= defaulted_from {
                        format!("?{ty}")
                    } else {
                        ty
                    }
                }
            })
            .collect();
        (params, multiname_qname(pool, method.return_type))
    }
    match t.tag() {
        Some(TraitTag::Slot | TraitTag::Const) => (
            Vec::new(),
            t.type_name().and_then(|idx| multiname_qname(pool, idx)),
            false,
        ),
        Some(TraitTag::Method | TraitTag::Function) => {
            let Some(m) = t.method_idx().and_then(|i| abc.methods.get(i.get())) else {
                return (Vec::new(), None, true);
            };
            let (params, value) = method_sig(pool, m);
            (params, value, true)
        }
        Some(TraitTag::Getter) => {
            let value = t
                .method_idx()
                .and_then(|i| abc.methods.get(i.get()))
                .and_then(|m| multiname_qname(pool, m.return_type));
            (Vec::new(), value, false)
        }
        Some(TraitTag::Setter) => {
            let params = t
                .method_idx()
                .and_then(|i| abc.methods.get(i.get()))
                .map_or_else(Vec::new, |m| method_sig(pool, m).0);
            (params, None, false)
        }
        _ => (Vec::new(), None, false),
    }
}

/// Namespaces of one trait's multiname (QName single, Multiname
/// set), as catalog facts.
pub(crate) fn trait_namespaces(pool: &ConstantPool, index: MultinameIdx) -> Vec<NamespaceFact> {
    fn view(pool: &ConstantPool, ns: NsIdx) -> Option<NamespaceFact> {
        let (kind, name) = pool.namespace(ns)?;
        let text = pool_str(pool, name)?;
        Some(NamespaceFact {
            kind: if kind == C_PRIVATE_NS {
                NsKindFact::Private
            } else if kind == C_PROTECTED_NS {
                NsKindFact::Protected
            } else if kind == C_STATIC_PROTECTED_NS {
                NsKindFact::StaticProtected
            } else if kind == C_PACKAGE_INTERNAL_NS {
                NsKindFact::Internal
            } else if kind == C_PACKAGE_NS {
                NsKindFact::Public
            } else {
                NsKindFact::Custom
            },
            uri: text,
        })
    }
    match pool.multiname(index) {
        Some(Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. }) => {
            view(pool, NsIdx(*ns)).into_iter().collect()
        }
        Some(Multiname::Multiname { ns_set, .. }) => pool
            .ns_set(crate::model::NsSetIdx(*ns_set))
            .map_or_else(Vec::new, |set| {
                set.iter().filter_map(|ns| view(pool, *ns)).collect()
            }),
        _ => Vec::new(),
    }
}

/// Merge one trait into the detail list by (name, static, data).
#[expect(
    clippy::too_many_arguments,
    reason = "single call site merging ABC trait parts (kind/static/signature); bundling would obscure the merge"
)]
pub(crate) fn merge_trait_detail(
    details: &mut Vec<CatalogMemberDetail>,
    name: &str,
    namespaces: Vec<NamespaceFact>,
    t: &Trait,
    is_static: bool,
    param_types: Vec<String>,
    value_type: Option<String>,
    is_method_trait: bool,
) {
    let init_null = t.tag() == Some(TraitTag::Const) && t.value.kind == C_NULL;
    let (has_get, has_set, has_method, is_const, is_data) = match t.tag() {
        Some(TraitTag::Slot) => (true, true, false, false, true),
        Some(TraitTag::Const) => (true, false, false, true, true),
        Some(TraitTag::Getter) => (true, false, false, false, false),
        Some(TraitTag::Setter) => (false, true, false, false, false),
        Some(TraitTag::Method | TraitTag::Function) => (false, false, true, false, false),
        _ => return,
    };
    if let Some(existing) = details
        .iter_mut()
        .find(|d| d.name == name && d.is_static == is_static && d.is_data == is_data)
    {
        for ns in namespaces {
            if !existing.namespaces.contains(&ns) {
                existing.namespaces.push(ns);
            }
        }
        existing.has_get |= has_get;
        existing.has_set |= has_set;
        existing.has_method |= has_method;
        existing.is_const |= is_const;
        existing.init_null |= init_null;
        existing.is_final |= t.is_final();
        if (is_method_trait || existing.param_types.is_empty()) && !param_types.is_empty() {
            existing.param_types.clone_from(&param_types);
        }
        if existing.value_type.is_none() {
            existing.value_type.clone_from(&value_type);
        }
    } else {
        details.push(CatalogMemberDetail {
            name: name.to_string(),
            namespaces,
            has_get,
            has_set,
            has_method,
            is_static,
            is_const,
            is_final: t.is_final(),
            is_data,
            param_types,
            value_type,
            init_null,
        });
    }
}
