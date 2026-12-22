// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Multiname.toString` / `namespaceToString` /
//! `namespaceSetToString` rendering for ASM export
//! (layout split of `asm_render`).

use ash_abc_core::constant_pool::Multiname;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::dotted_chain::DottedChain;

use super::asm_render::escape_pcode_string;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_EXPLICIT;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_NAMESPACE;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PRIVATE;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_PROTECTED;
use crate::flash::abc::avm2::avm2_constant_pool::KIND_STATIC_PROTECTED;

/// Namespace kind display name (Java
/// `Namespace.getKindStr`).
fn namespace_kind_str(kind: i32) -> &'static str {
    match kind {
        KIND_NAMESPACE => "Namespace",
        KIND_PRIVATE => "PrivateNamespace",
        KIND_PACKAGE => "PackageNamespace",
        KIND_PACKAGE_INTERNAL => "PackageInternalNs",
        KIND_PROTECTED => "ProtectedNamespace",
        KIND_EXPLICIT => "ExplicitNamespace",
        KIND_STATIC_PROTECTED => "StaticProtectedNs",
        _ => "?",
    }
}

/// Java `Multiname.namespaceToString`.
#[must_use]
pub fn namespace_to_string(constants: &Avm2ConstantPool, index: i32) -> String {
    if index == 0 {
        return "null".to_string();
    }
    if index >= constants.get_namespace_count() {
        return format!("Unknown({index})");
    }
    let kind = constants.namespace_kind(index);
    let name_index = constants.namespace_name_index(index);
    let mut name: Option<String> = if name_index == 0 {
        None
    } else {
        Some(constants.get_string(name_index))
    };
    let mut sub: i32 = -1;
    for n in 1..constants.get_namespace_count() {
        if constants.namespace_kind(n) == kind && constants.namespace_name_index(n) == name_index {
            sub += 1;
        }
        if n == index {
            break;
        }
    }
    let mut version_add = String::new();
    if let Some(name_str) = &mut name
        && !name_str.is_empty()
        && let Some(last) = name_str.chars().last()
        && (0xE000..=0xF8FF).contains(&(last as u32))
    {
        name_str.pop();
        version_add = format!("\\u{:04x}", last as u32);
    }
    let name_part = match &name {
        None => "null".to_string(),
        Some(name_str) => format!("\"{}{}\"", escape_pcode_string(name_str), version_add),
    };
    let sub_part = if sub > 0 {
        format!(",\"{sub}\"")
    } else {
        String::new()
    };
    format!("{}({}{})", namespace_kind_str(kind), name_part, sub_part)
}

/// Java `Multiname.namespaceSetToString`.
#[must_use]
pub fn namespace_set_to_string(constants: &Avm2ConstantPool, index: i32) -> String {
    if index == 0 {
        return "null".to_string();
    }
    if index >= i32::try_from(constants.abc().pool.ns_sets.len()).unwrap_or(i32::MAX) {
        return format!("Unknown({index})");
    }
    let mut ret = String::from("[");
    for (n, ns) in constants.namespace_set(index).iter().enumerate() {
        if n > 0 {
            ret.push(',');
        }
        ret.push_str(&namespace_to_string(
            constants,
            i32::try_from(*ns).unwrap_or(0),
        ));
    }
    ret.push(']');
    ret
}

/// Quoted name or `null` (Java inline ternaries).
fn quoted_name(constants: &Avm2ConstantPool, name_index: u32) -> String {
    if name_index == 0 {
        "null".to_string()
    } else {
        format!(
            "\"{}\"",
            escape_pcode_string(&constants.get_string(i32::try_from(name_index).unwrap_or(0)))
        )
    }
}

/// Java `Multiname.toString(constants, fqn)` (the
/// fully-qualified list is threaded but unused by
/// the Java body except through TypeName recursion).
#[must_use]
pub fn multiname_to_string(
    constants: &Avm2ConstantPool,
    index: i32,
    fully_qualified_names: &[DottedChain],
) -> String {
    let _ = fully_qualified_names;
    if index == 0 {
        return "null".to_string();
    }
    let Some(multiname) = constants.get_multiname(index) else {
        return String::new();
    };
    match multiname {
        Multiname::QName { ns, name } | Multiname::QNameA { ns, name } => {
            let kind_str = if matches!(multiname, Multiname::QName { .. }) {
                "QName"
            } else {
                "QNameA"
            };
            format!(
                "{}({},{})",
                kind_str,
                namespace_to_string(constants, i32::try_from(*ns).unwrap_or(0)),
                quoted_name(constants, *name)
            )
        }
        Multiname::RTQName { name } | Multiname::RTQNameA { name } => {
            let kind_str = if matches!(multiname, Multiname::RTQName { .. }) {
                "RTQName"
            } else {
                "RTQNameA"
            };
            // Upstream quirk preserved: the closing
            // quote is appended unconditionally.
            format!("{}({}\"", kind_str, quoted_name(constants, *name))
        }
        Multiname::RTQNameL => "RTQNameL()".to_string(),
        Multiname::RTQNameLA => "RTQNameLA()".to_string(),
        Multiname::Multiname { name, ns_set } | Multiname::MultinameA { name, ns_set } => {
            let kind_str = if matches!(multiname, Multiname::Multiname { .. }) {
                "Multiname"
            } else {
                "MultinameA"
            };
            format!(
                "{}({},{})",
                kind_str,
                quoted_name(constants, *name),
                namespace_set_to_string(constants, i32::try_from(*ns_set).unwrap_or(0))
            )
        }
        Multiname::MultinameL { ns_set } | Multiname::MultinameLA { ns_set } => {
            let kind_str = if matches!(multiname, Multiname::MultinameL { .. }) {
                "MultinameL"
            } else {
                "MultinameLA"
            };
            format!(
                "{}({})",
                kind_str,
                namespace_set_to_string(constants, i32::try_from(*ns_set).unwrap_or(0))
            )
        }
        Multiname::TypeName { name, params } => {
            let mut ret = format!(
                "TypeName({}<",
                multiname_to_string(
                    constants,
                    i32::try_from(*name).unwrap_or(0),
                    fully_qualified_names,
                )
            );
            for (i, param) in params.iter().enumerate() {
                if i > 0 {
                    ret.push(',');
                }
                ret.push_str(&multiname_to_string(
                    constants,
                    i32::try_from(*param).unwrap_or(0),
                    fully_qualified_names,
                ));
            }
            ret.push_str(">)");
            ret
        }
    }
}
