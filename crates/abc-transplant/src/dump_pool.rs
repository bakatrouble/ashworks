// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic dump pool helpers: pool index to stable text.
use swf::avm2::types::{ConstantPool, DefaultValue, Index, Multiname, Trait, TraitKind};

pub(crate) fn idx_usize(v: u32) -> Option<usize> {
    usize::try_from(v).ok()
}

pub(crate) fn str_text(pool: &ConstantPool, idx: Index<String>) -> String {
    let v = idx.as_u30();
    if v == 0 {
        return "<null>".to_string();
    }
    let s = idx_usize(v - 1).and_then(|i| pool.strings.get(i));
    match s {
        Some(b) => format!("{:?}", String::from_utf8_lossy(b)),
        None => format!("<bad-string#{v}>"),
    }
}

pub(crate) fn ns_text(pool: &ConstantPool, idx: Index<swf::avm2::types::Namespace>) -> String {
    let v = idx.as_u30();
    if v == 0 {
        return "<null>".to_string();
    }
    let ns = idx_usize(v - 1).and_then(|i| pool.namespaces.get(i));
    match ns {
        None => format!("<bad-ns#{v}>"),
        Some(n) => {
            let (kind, name) = match *n {
                swf::avm2::types::Namespace::Namespace(i) => ("Namespace", i),
                swf::avm2::types::Namespace::Package(i) => ("Package", i),
                swf::avm2::types::Namespace::PackageInternal(i) => ("PackageInternal", i),
                swf::avm2::types::Namespace::Protected(i) => ("Protected", i),
                swf::avm2::types::Namespace::Explicit(i) => ("Explicit", i),
                swf::avm2::types::Namespace::StaticProtected(i) => ("StaticProtected", i),
                swf::avm2::types::Namespace::Private(i) => ("Private", i),
            };
            format!("{kind}({})", str_text(pool, name))
        }
    }
}

pub(crate) fn nsset_text(
    pool: &ConstantPool,
    idx: Index<Vec<Index<swf::avm2::types::Namespace>>>,
) -> String {
    let v = idx.as_u30();
    if v == 0 {
        return "<null>".to_string();
    }
    let s = idx_usize(v - 1).and_then(|i| pool.namespace_sets.get(i));
    match s {
        None => format!("<bad-nsset#{v}>"),
        Some(set) => {
            let parts: Vec<String> = set.iter().map(|n| ns_text(pool, *n)).collect();
            format!("[{}]", parts.join(","))
        }
    }
}

pub(crate) fn mn_text(pool: &ConstantPool, idx: Index<Multiname>) -> String {
    let v = idx.as_u30();
    if v == 0 {
        return "*".to_string();
    }
    let mn = idx_usize(v - 1).and_then(|i| pool.multinames.get(i));
    match mn {
        None => format!("<bad-mn#{v}>"),
        Some(m) => match m {
            Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
                let q = if matches!(m, Multiname::QName { .. }) {
                    "QName"
                } else {
                    "QNameA"
                };
                format!(
                    "{q}({}:{})",
                    ns_text(pool, *namespace),
                    str_text(pool, *name)
                )
            }
            Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
                let q = if matches!(m, Multiname::RTQName { .. }) {
                    "RTQName"
                } else {
                    "RTQNameA"
                };
                format!("{q}({})", str_text(pool, *name))
            }
            Multiname::RTQNameL | Multiname::RTQNameLA => {
                if matches!(m, Multiname::RTQNameL) {
                    "RTQNameL".to_string()
                } else {
                    "RTQNameLA".to_string()
                }
            }
            Multiname::Multiname {
                namespace_set,
                name,
            }
            | Multiname::MultinameA {
                namespace_set,
                name,
            } => {
                let q = if matches!(m, Multiname::Multiname { .. }) {
                    "MName"
                } else {
                    "MNameA"
                };
                format!(
                    "{q}({}:{})",
                    nsset_text(pool, *namespace_set),
                    str_text(pool, *name)
                )
            }
            Multiname::MultinameL { namespace_set } | Multiname::MultinameLA { namespace_set } => {
                let q = if matches!(m, Multiname::MultinameL { .. }) {
                    "MNameL"
                } else {
                    "MNameLA"
                };
                format!("{q}({})", nsset_text(pool, *namespace_set))
            }
            Multiname::TypeName {
                base_type,
                parameters,
            } => {
                let ps: Vec<String> = parameters.iter().map(|p| mn_text(pool, *p)).collect();
                format!("Type({}<{}>)", mn_text(pool, *base_type), ps.join(","))
            }
        },
    }
}

pub(crate) fn default_text(pool: &ConstantPool, dv: DefaultValue) -> String {
    match dv {
        DefaultValue::Undefined => "undefined".to_string(),
        DefaultValue::Null => "null".to_string(),
        DefaultValue::True => "true".to_string(),
        DefaultValue::False => "false".to_string(),
        DefaultValue::String(i) => format!("string:{}", str_text(pool, i)),
        DefaultValue::Int(i) => format!("int:{}", int_at(&pool.ints, i.as_u30())),
        DefaultValue::Uint(i) => format!("uint:{}", uint_at(&pool.uints, i.as_u30())),
        DefaultValue::Double(i) => format!("double:{}", double_at(&pool.doubles, i.as_u30())),
        DefaultValue::Namespace(i) => format!("ns:{}", ns_text(pool, i)),
        DefaultValue::Private(i) => format!("private:{}", ns_text(pool, i)),
        DefaultValue::Package(i) => format!("package:{}", ns_text(pool, i)),
        DefaultValue::PackageInternal(i) => format!("packageinternal:{}", ns_text(pool, i)),
        DefaultValue::Protected(i) => format!("protected:{}", ns_text(pool, i)),
        DefaultValue::Explicit(i) => format!("explicit:{}", ns_text(pool, i)),
        DefaultValue::StaticProtected(i) => format!("staticprotected:{}", ns_text(pool, i)),
    }
}

pub(crate) fn int_at(v: &[i32], w: u32) -> String {
    if w == 0 {
        return "<null>".to_string();
    }
    idx_usize(w - 1)
        .and_then(|i| v.get(i))
        .map_or_else(|| format!("<bad-int#{w}>"), ToString::to_string)
}

pub(crate) fn uint_at(v: &[u32], w: u32) -> String {
    if w == 0 {
        return "<null>".to_string();
    }
    idx_usize(w - 1)
        .and_then(|i| v.get(i))
        .map_or_else(|| format!("<bad-uint#{w}>"), ToString::to_string)
}

pub(crate) fn double_at(v: &[f64], w: u32) -> String {
    if w == 0 {
        return "<null>".to_string();
    }
    idx_usize(w - 1)
        .and_then(|i| v.get(i))
        .map_or_else(|| format!("<bad-double#{w}>"), ToString::to_string)
}

pub(crate) fn trait_kind_name(k: &TraitKind) -> &'static str {
    match k {
        TraitKind::Slot { .. } => "Slot",
        TraitKind::Method { .. } => "Method",
        TraitKind::Getter { .. } => "Getter",
        TraitKind::Setter { .. } => "Setter",
        TraitKind::Class { .. } => "Class",
        TraitKind::Function { .. } => "Function",
        TraitKind::Const { .. } => "Const",
    }
}

pub(crate) fn trait_method_idx(t: &Trait) -> Option<u32> {
    match &t.kind {
        TraitKind::Method { method, .. }
        | TraitKind::Getter { method, .. }
        | TraitKind::Setter { method, .. } => Some(method.as_u30()),
        TraitKind::Function { function, .. } => Some(function.as_u30()),
        _ => None,
    }
}

pub(crate) fn method_sig(pool: &ConstantPool, m: &swf::avm2::types::Method) -> String {
    let mut ps = Vec::new();
    for p in &m.params {
        let nm = p.name.map_or("<none>".to_string(), |n| str_text(pool, n));
        let dv = p
            .default_value
            .as_ref()
            .map_or("-".to_string(), |d| default_text(pool, *d));
        ps.push(format!("{}:{}={}", nm, mn_text(pool, p.kind), dv));
    }
    format!(
        "name={} ret={} params=[{}] flags={:?}",
        str_text(pool, m.name),
        mn_text(pool, m.return_type),
        ps.join(","),
        m.flags
    )
}

pub(crate) fn method_ref(m: u32, method_label: &[String]) -> String {
    idx_usize(m)
        .and_then(|i| method_label.get(i))
        .map_or_else(|| format!("<bad-method#{m}>"), Clone::clone)
}

pub(crate) fn trait_text(pool: &ConstantPool, t: &Trait, method_label: &[String]) -> String {
    let name = mn_text(pool, t.name);
    let kind = trait_kind_name(&t.kind);
    let body = match &t.kind {
        TraitKind::Slot {
            slot_id,
            type_name,
            value,
        } => {
            let dv = value
                .as_ref()
                .map_or("-".to_string(), |d| default_text(pool, *d));
            format!("slot={slot_id} type={} val={dv}", mn_text(pool, *type_name))
        }
        TraitKind::Const {
            slot_id,
            type_name,
            value,
        } => {
            let dv = value
                .as_ref()
                .map_or("-".to_string(), |d| default_text(pool, *d));
            format!("slot={slot_id} type={} val={dv}", mn_text(pool, *type_name))
        }
        TraitKind::Method { disp_id, method }
        | TraitKind::Getter { disp_id, method }
        | TraitKind::Setter { disp_id, method } => {
            format!(
                "disp={disp_id} method={}",
                method_ref(method.as_u30(), method_label)
            )
        }
        TraitKind::Function { slot_id, function } => {
            format!(
                "slot={slot_id} func={}",
                method_ref(function.as_u30(), method_label)
            )
        }
        TraitKind::Class { slot_id, class } => {
            format!("slot={slot_id} class={}", class.as_u30())
        }
    };
    format!(
        "{kind} {name} {body} final={} override={}",
        t.is_final, t.is_override
    )
}
