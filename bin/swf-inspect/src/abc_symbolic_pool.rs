//! Constant-pool resolution for the symbolic ABC dump: every pool
//! index rendered as the text it denotes, canonically (namespace sets
//! sorted, so set-member pool order cannot leak into the text).
//!
//! Pool vectors in `swf` types are 0-based in memory and 1-based on
//! the wire (wire 0 is the null/absent slot). Out-of-range indices
//! render as `<bad-…#wire>` markers naming the wire index.

use swf::avm2::types::{
    AbcFile, ConstantPool, DefaultValue, Index, Method, Multiname, Namespace, Trait, TraitKind,
};

pub(crate) fn idx_usize(v: u32) -> Option<usize> {
    usize::try_from(v).ok()
}

/// Wire-indexed pool lookup: wire 0 (null) and out-of-range → `None`.
fn at<T>(pool: &[T], wire: u32) -> Option<&T> {
    if wire == 0 {
        return None;
    }
    idx_usize(wire - 1).and_then(|i| pool.get(i))
}

pub(crate) fn string_text(pool: &ConstantPool, idx: Index<String>) -> String {
    let wire = idx.as_u30();
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.strings, wire) {
        Some(bytes) => format!("{:?}", String::from_utf8_lossy(bytes)),
        None => format!("<bad-string#{wire}>"),
    }
}

fn namespace_name(ns: Namespace) -> Index<String> {
    match ns {
        Namespace::Namespace(i)
        | Namespace::Package(i)
        | Namespace::PackageInternal(i)
        | Namespace::Protected(i)
        | Namespace::Explicit(i)
        | Namespace::StaticProtected(i)
        | Namespace::Private(i) => i,
    }
}

fn namespace_kind_name(ns: Namespace) -> &'static str {
    match ns {
        Namespace::Namespace(_) => "Namespace",
        Namespace::Package(_) => "Package",
        Namespace::PackageInternal(_) => "PackageInternal",
        Namespace::Protected(_) => "Protected",
        Namespace::Explicit(_) => "Explicit",
        Namespace::StaticProtected(_) => "StaticProtected",
        Namespace::Private(_) => "Private",
    }
}

pub(crate) fn namespace_text(pool: &ConstantPool, idx: Index<Namespace>) -> String {
    let wire = idx.as_u30();
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.namespaces, wire) {
        None => format!("<bad-ns#{wire}>"),
        Some(ns) => format!(
            "{}({})",
            namespace_kind_name(*ns),
            string_text(pool, namespace_name(*ns))
        ),
    }
}

/// Namespace-set text with members resolved, sorted, and deduped:
/// a set renders identically regardless of pool/member order.
pub(crate) fn namespace_set_text(pool: &ConstantPool, idx: Index<Vec<Index<Namespace>>>) -> String {
    let wire = idx.as_u30();
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.namespace_sets, wire) {
        None => format!("<bad-nsset#{wire}>"),
        Some(set) => {
            let mut members: Vec<String> = set.iter().map(|n| namespace_text(pool, *n)).collect();
            members.sort();
            members.dedup();
            format!("[{}]", members.join(","))
        }
    }
}

pub(crate) fn multiname_text(pool: &ConstantPool, idx: Index<Multiname>) -> String {
    let wire = idx.as_u30();
    if wire == 0 {
        return "*".to_owned();
    }
    match at(&pool.multinames, wire) {
        None => format!("<bad-mn#{wire}>"),
        Some(mn) => multiname_render(pool, mn),
    }
}

fn multiname_render(pool: &ConstantPool, mn: &Multiname) -> String {
    match mn {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            let flavor = if matches!(mn, Multiname::QName { .. }) {
                "QName"
            } else {
                "QNameA"
            };
            format!(
                "{flavor}({}:{})",
                namespace_text(pool, *namespace),
                string_text(pool, *name)
            )
        }
        Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
            let flavor = if matches!(mn, Multiname::RTQName { .. }) {
                "RTQName"
            } else {
                "RTQNameA"
            };
            format!("{flavor}({})", string_text(pool, *name))
        }
        Multiname::RTQNameL | Multiname::RTQNameLA =>
        {
            #[allow(clippy::match_same_arms, reason = "distinct spellings per variant")]
            match mn {
                Multiname::RTQNameL => "RTQNameL".to_owned(),
                _ => "RTQNameLA".to_owned(),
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
            let flavor = if matches!(mn, Multiname::Multiname { .. }) {
                "Multiname"
            } else {
                "MultinameA"
            };
            format!(
                "{flavor}({}:{})",
                namespace_set_text(pool, *namespace_set),
                string_text(pool, *name)
            )
        }
        Multiname::MultinameL { namespace_set } | Multiname::MultinameLA { namespace_set } => {
            let flavor = if matches!(mn, Multiname::MultinameL { .. }) {
                "MultinameL"
            } else {
                "MultinameLA"
            };
            format!("{flavor}({})", namespace_set_text(pool, *namespace_set))
        }
        Multiname::TypeName {
            base_type,
            parameters,
        } => {
            let params: Vec<String> = parameters
                .iter()
                .map(|p| multiname_text(pool, *p))
                .collect();
            format!(
                "TypeName({}<{}>)",
                multiname_text(pool, *base_type),
                params.join(",")
            )
        }
    }
}

pub(crate) fn int_at(pool: &ConstantPool, wire: u32) -> String {
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.ints, wire) {
        Some(v) => v.to_string(),
        None => format!("<bad-int#{wire}>"),
    }
}

pub(crate) fn uint_at(pool: &ConstantPool, wire: u32) -> String {
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.uints, wire) {
        Some(v) => v.to_string(),
        None => format!("<bad-uint#{wire}>"),
    }
}

pub(crate) fn double_at(pool: &ConstantPool, wire: u32) -> String {
    if wire == 0 {
        return "<null>".to_owned();
    }
    match at(&pool.doubles, wire) {
        Some(v) => format!("{v}"),
        None => format!("<bad-double#{wire}>"),
    }
}

pub(crate) fn default_text(pool: &ConstantPool, dv: DefaultValue) -> String {
    match dv {
        DefaultValue::Undefined => "undefined".to_owned(),
        DefaultValue::Null => "null".to_owned(),
        DefaultValue::True => "true".to_owned(),
        DefaultValue::False => "false".to_owned(),
        DefaultValue::String(i) => format!("string:{}", string_text(pool, i)),
        DefaultValue::Int(i) => format!("int:{}", int_at(pool, i.as_u30())),
        DefaultValue::Uint(i) => format!("uint:{}", uint_at(pool, i.as_u30())),
        DefaultValue::Double(i) => format!("double:{}", double_at(pool, i.as_u30())),
        DefaultValue::Namespace(i) => format!("ns:{}", namespace_text(pool, i)),
        DefaultValue::Package(i) => format!("package:{}", namespace_text(pool, i)),
        DefaultValue::PackageInternal(i) => {
            format!("packageinternal:{}", namespace_text(pool, i))
        }
        DefaultValue::Protected(i) => format!("protected:{}", namespace_text(pool, i)),
        DefaultValue::Explicit(i) => format!("explicit:{}", namespace_text(pool, i)),
        DefaultValue::StaticProtected(i) => {
            format!("staticprotected:{}", namespace_text(pool, i))
        }
        DefaultValue::Private(i) => format!("private:{}", namespace_text(pool, i)),
    }
}

pub(crate) fn trait_kind_name(kind: &TraitKind) -> &'static str {
    match kind {
        TraitKind::Slot { .. } => "Slot",
        TraitKind::Method { .. } => "Method",
        TraitKind::Getter { .. } => "Getter",
        TraitKind::Setter { .. } => "Setter",
        TraitKind::Class { .. } => "Class",
        TraitKind::Function { .. } => "Function",
        TraitKind::Const { .. } => "Const",
    }
}

/// Method-table index referenced by a trait, if any.
pub(crate) fn trait_method_index(t: &Trait) -> Option<u32> {
    match &t.kind {
        TraitKind::Method { method, .. }
        | TraitKind::Getter { method, .. }
        | TraitKind::Setter { method, .. } => Some(method.as_u30()),
        TraitKind::Function { function, .. } => Some(function.as_u30()),
        _ => None,
    }
}

/// Method signature with every pool index resolved.
pub(crate) fn method_signature(pool: &ConstantPool, m: &Method) -> String {
    let params: Vec<String> = m
        .params
        .iter()
        .map(|p| {
            let name = p
                .name
                .map_or_else(|| "<none>".to_owned(), |n| string_text(pool, n));
            let dv = p
                .default_value
                .map_or_else(|| "-".to_owned(), |d| default_text(pool, d));
            format!("{}:{}={}", name, multiname_text(pool, p.kind), dv)
        })
        .collect();
    format!(
        "name={} ret={} params=[{}] flags={:?}",
        string_text(pool, m.name),
        multiname_text(pool, m.return_type),
        params.join(","),
        m.flags
    )
}

/// One trait with name and payload resolved; method/class references
/// go through `resolve_method` / render as wire indices for classes.
pub(crate) fn trait_text(
    abc: &AbcFile,
    t: &Trait,
    resolve_method: &dyn Fn(u32) -> String,
) -> String {
    let pool = &abc.constant_pool;
    let name = multiname_text(pool, t.name);
    let kind = trait_kind_name(&t.kind);
    let body = match &t.kind {
        TraitKind::Slot {
            slot_id,
            type_name,
            value,
        } => {
            let dv = value.map_or_else(|| "-".to_owned(), |d| default_text(pool, d));
            format!(
                "slot={slot_id} type={} val={dv}",
                multiname_text(pool, *type_name)
            )
        }
        TraitKind::Const {
            slot_id,
            type_name,
            value,
        } => {
            let dv = value.map_or_else(|| "-".to_owned(), |d| default_text(pool, d));
            format!(
                "slot={slot_id} type={} val={dv}",
                multiname_text(pool, *type_name)
            )
        }
        TraitKind::Method { disp_id, method }
        | TraitKind::Getter { disp_id, method }
        | TraitKind::Setter { disp_id, method } => {
            format!("disp={disp_id} method={}", resolve_method(method.as_u30()))
        }
        TraitKind::Function { slot_id, function } => {
            format!("slot={slot_id} func={}", resolve_method(function.as_u30()))
        }
        TraitKind::Class { slot_id, class } => {
            let target = idx_usize(class.as_u30())
                .and_then(|i| abc.instances.get(i))
                .map_or_else(
                    || format!("<bad-class#{}>", class.as_u30()),
                    |inst| multiname_text(pool, inst.name),
                );
            format!("slot={slot_id} class={target}")
        }
    };
    let metadata = if t.metadata.is_empty() {
        String::new()
    } else {
        let names: Vec<String> = t
            .metadata
            .iter()
            .map(
                |m| match idx_usize(m.as_u30()).and_then(|i| abc.metadata.get(i)) {
                    Some(md) => string_text(pool, md.name),
                    None => format!("<bad-metadata#{}>", m.as_u30()),
                },
            )
            .collect();
        format!(" metadata=[{}]", names.join(","))
    };
    format!(
        "{kind} {name} {body} final={} override={}{metadata}",
        t.is_final, t.is_override
    )
}
