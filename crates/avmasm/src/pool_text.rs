//! Constant-pool text resolution over the `swf` crate's ABC
//! types: strings, namespaces, namespace sets and multinames
//! rendered the way ASM listings spell them (`QName(...)`,
//! `Multiname(...)`, `PackageNamespace("...")`). Garbage indices
//! render as `<bad-...>` markers instead of failing.

use swf::avm2::types::{AbcFile, ConstantPool, Multiname, Namespace};

pub(crate) fn idx_usize(wire: u32) -> Option<usize> {
    usize::try_from(wire).ok().filter(|&i| i > 0).map(|i| i - 1)
}

pub(crate) fn string_at(pool: &ConstantPool, wire: u32) -> String {
    idx_usize(wire)
        .and_then(|i| pool.strings.get(i))
        .map_or_else(String::new, |b| String::from_utf8_lossy(b).into_owned())
}

pub(crate) fn int_at(pool: &ConstantPool, wire: u32) -> i32 {
    idx_usize(wire)
        .and_then(|i| pool.ints.get(i))
        .copied()
        .unwrap_or(0)
}

pub(crate) fn uint_at(pool: &ConstantPool, wire: u32) -> u32 {
    idx_usize(wire)
        .and_then(|i| pool.uints.get(i))
        .copied()
        .unwrap_or(0)
}

pub(crate) fn double_at(pool: &ConstantPool, wire: u32) -> f64 {
    idx_usize(wire)
        .and_then(|i| pool.doubles.get(i))
        .copied()
        .unwrap_or(0.0)
}

fn namespace_kind_and_name(pool: &ConstantPool, wire: u32) -> Option<(&'static str, String)> {
    let ns = idx_usize(wire).and_then(|i| pool.namespaces.get(i))?;
    let (kind, name) = match ns {
        Namespace::Namespace(i) => ("Namespace", *i),
        Namespace::Package(i) => ("PackageNamespace", *i),
        Namespace::PackageInternal(i) => ("PackageInternalNamespace", *i),
        Namespace::Protected(i) => ("ProtectedNamespace", *i),
        Namespace::Explicit(i) => ("ExplicitNamespace", *i),
        Namespace::StaticProtected(i) => ("StaticProtectedNamespace", *i),
        Namespace::Private(i) => ("PrivateNamespace", *i),
    };
    Some((kind, string_at(pool, name.as_u30())))
}

pub(crate) fn namespace_text(pool: &ConstantPool, wire: u32) -> String {
    namespace_kind_and_name(pool, wire).map_or_else(
        || "null".to_owned(),
        |(kind, name)| format!("{kind}(\"{name}\")"),
    )
}

pub(crate) fn namespace_set_text(pool: &ConstantPool, wire: u32) -> String {
    let Some(set) = idx_usize(wire).and_then(|i| pool.namespace_sets.get(i)) else {
        return format!("<bad-ns-set#{wire}>");
    };
    set.iter()
        .map(|ns| namespace_text(pool, ns.as_u30()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn multiname_text(pool: &ConstantPool, wire: u32) -> String {
    let Some(mn) = idx_usize(wire).and_then(|i| pool.multinames.get(i)) else {
        return format!("<bad-multiname#{wire}>");
    };
    match mn {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            format!(
                "QName({},{:?})",
                namespace_text(pool, namespace.as_u30()),
                string_at(pool, name.as_u30())
            )
        }
        Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
            format!("RTQName({:?})", string_at(pool, name.as_u30()))
        }
        Multiname::RTQNameL => "RTQNameL".to_owned(),
        Multiname::RTQNameLA => "RTQNameLA".to_owned(),
        Multiname::Multiname {
            namespace_set,
            name,
        } => format!(
            "Multiname([{}]:{:?})",
            namespace_set_text(pool, namespace_set.as_u30()),
            string_at(pool, name.as_u30())
        ),
        Multiname::MultinameA {
            namespace_set,
            name,
        } => format!(
            "MultinameA([{}]:{:?})",
            namespace_set_text(pool, namespace_set.as_u30()),
            string_at(pool, name.as_u30())
        ),
        Multiname::MultinameL { namespace_set } => format!(
            "MultinameL([{}])",
            namespace_set_text(pool, namespace_set.as_u30())
        ),
        Multiname::MultinameLA { namespace_set } => format!(
            "MultinameLA([{}])",
            namespace_set_text(pool, namespace_set.as_u30())
        ),
        Multiname::TypeName {
            base_type,
            parameters,
        } => {
            let params: Vec<String> = parameters
                .iter()
                .map(|p| multiname_text(pool, p.as_u30()))
                .collect();
            format!(
                "TypeName({},[{}])",
                multiname_text(pool, base_type.as_u30()),
                params.join(", ")
            )
        }
    }
}

/// Class name for a `newclass` operand (instance name multiname).
pub(crate) fn class_text(abc: &AbcFile, wire: u32) -> String {
    idx_usize(wire)
        .and_then(|i| abc.instances.get(i))
        .map_or_else(
            || format!("<bad-class#{wire}>"),
            |inst| multiname_text(&abc.constant_pool, inst.name.as_u30()),
        )
}
