//! ASC-context builtin member tables for member-access checks.
//!
//! Boundary (probed against the binary SDK 4.16.1 reference,
//! see `docs/workflow/asdoc.md` §7): a builtin receiver is
//! checked exactly when its ASC `TypeValue` prototype is not
//! dynamic. ASC marks an ABC class dynamic when its instance
//! lacks the sealed flag (`AbcParser.java:781,836`), and
//! `ConstantEvaluator.java:555,810,1010,1485` reports undefined
//! members only on non-dynamic bases — with two special cases:
//! `Function` receivers are checked despite being dynamic
//! (the `cx.functionType()` clause), and parameterized
//! `Vector.<T>` receivers are checked because instantiation
//! creates a fresh non-dynamic prototype inheriting the
//! `Vector$object` slots (`TypeValue.java:385-408`, only
//! `is_final` is copied — `:322-325`). Type-name receivers
//! (`String.x`) resolve against the class frame, which is a
//! `TypeValue` (`isDynamic() == false`,
//! `TypeValue.java:251`), so they are always checked.
//! `Class`-typed receivers are the remaining special case:
//! value access is unchecked but every call reports the plain
//! undefined-method error (`ConstantEvaluator.java:543-566`).
//!
//! Table source: the embedded tables (`builtins.generated.rs`)
//! are generated from the playerglobal 27.0 ABC traits — the
//! same source ASC populates its builtin prototypes from
//! (`AbcParser.java:807-814` reuses the `Context` builtin
//! `TypeValue` for builtin names). At runtime, tables parsed
//! from SWCs the tool actually loads (`flex-swc`
//! `member_tables_from_swc`, via `swcinput`) override the
//! embedded entry per type, so a user-supplied playerglobal
//! version wins. Only ASC-context builtin keys are consulted;
//! other SWC types stay unchecked (open ancestry, §7).

use std::collections::HashMap;

use flex_swc::{LibraryMemberKind, LibraryMemberTables};

use crate::asdoc::sigrefs::BUILTINS;
use crate::asdoc::universe::{MemberInfo, MemberKind};

use crate::asdoc::builtins_generated::{EMBEDDED_TYPES, EmbeddedType};

/// ABC dotted name of the untyped-vector template type.
pub(crate) const VECTOR_OBJECT_KEY: &str = "__AS3__.vec.Vector$object";

/// One builtin type's split member tables.
#[derive(Clone, Debug)]
pub(crate) struct BuiltinType {
    pub instance: HashMap<String, MemberInfo>,
    pub statics: HashMap<String, MemberInfo>,
    pub supers: Vec<String>,
    pub dynamic: bool,
}

fn kind_of(code: u8) -> MemberKind {
    match code {
        0 => MemberKind::Method,
        1 => MemberKind::Getter,
        2 => MemberKind::Setter,
        _ => MemberKind::Field,
    }
}

fn member_from_embedded(member: &crate::asdoc::builtins_generated::EmbeddedMember) -> MemberInfo {
    MemberInfo {
        ty: Some(member.ty.to_string()),
        kind: kind_of(member.kind),
        is_static: false,
        is_private: false,
    }
}

fn embedded_type(entry: &EmbeddedType) -> BuiltinType {
    BuiltinType {
        instance: entry
            .instance
            .iter()
            .map(|m| (m.name.to_string(), member_from_embedded(m)))
            .collect(),
        statics: entry
            .statics
            .iter()
            .map(|m| {
                let mut info = member_from_embedded(m);
                info.is_static = true;
                (m.name.to_string(), info)
            })
            .collect(),
        supers: entry
            .supers
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        dynamic: entry.dynamic,
    }
}

/// Map a flex-swc return base name to a type-key token.
fn return_token(raw: &str) -> String {
    if raw.contains("Vector$") {
        VECTOR_OBJECT_KEY.to_string()
    } else {
        raw.to_string()
    }
}

pub(crate) fn member_from_library(member: &flex_swc::LibraryMember, is_static: bool) -> MemberInfo {
    let kind = match member.kind {
        LibraryMemberKind::Method => MemberKind::Method,
        LibraryMemberKind::Getter => MemberKind::Getter,
        LibraryMemberKind::Setter => MemberKind::Setter,
        LibraryMemberKind::Field => MemberKind::Field,
    };
    MemberInfo {
        ty: Some(return_token(&member.return_type)),
        kind,
        is_static,
        is_private: false,
    }
}

/// Public-namespace traits only (kinds 0x08 public / 0x16
/// package): private and package-internal traits are not
/// visible to unqualified member access from other classes.
pub(crate) fn public_members(
    map: &flex_swc::MemberInfoMap,
    key: &str,
    is_static: bool,
) -> HashMap<String, MemberInfo> {
    map.get(key).map_or_default(|members| {
        members
            .iter()
            .filter(|(_, m)| m.namespace_kind == 0x08 || m.namespace_kind == 0x16)
            .map(|(name, m)| (name.clone(), member_from_library(m, is_static)))
            .collect()
    })
}

/// Embedded tables with runtime-loaded SWC tables overriding
/// per type (only for ASC-context builtin keys).
#[must_use]
pub(crate) fn merged_tables(runtime: &LibraryMemberTables) -> HashMap<String, BuiltinType> {
    let mut tables: HashMap<String, BuiltinType> = EMBEDDED_TYPES
        .iter()
        .map(|entry| (entry.key.to_string(), embedded_type(entry)))
        .collect();
    for entry in EMBEDDED_TYPES {
        let key = entry.key;
        let present = runtime.instance.contains_key(key)
            || runtime.statics.contains_key(key)
            || runtime.supers.contains_key(key)
            || runtime.dynamic.contains(key);
        if !present {
            continue;
        }
        let supers = runtime
            .supers
            .get(key)
            .map_or_default(|s| vec![return_token(s)]);
        tables.insert(
            key.to_string(),
            BuiltinType {
                instance: public_members(&runtime.instance, key, false),
                statics: public_members(&runtime.statics, key, true),
                supers,
                dynamic: runtime.dynamic.contains(key),
            },
        );
    }
    tables
}

/// Whether `key` is a simple ASC-context builtin type name.
#[must_use]
pub(crate) fn is_simple_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

/// Element key of a synthesized `Vector.<elem>` type key.
#[must_use]
pub(crate) fn vector_elem(key: &str) -> Option<&str> {
    let inner = key.strip_prefix("Vector.<")?.strip_suffix('>')?;
    Some(inner)
}

/// Synthesized type key for a parameterized vector.
#[must_use]
pub(crate) fn vector_key(elem_key: &str) -> String {
    format!("Vector.<{elem_key}>")
}

/// Split a `Vector.<T>` source token into its element token.
#[must_use]
pub(crate) fn vector_token_elem(token: &str) -> Option<String> {
    let start = token.find("Vector.<")? + "Vector.<".len();
    if start == 0 || (start > "Vector.<".len() && !token[..start - "Vector.<".len()].ends_with('.'))
    {
        return None;
    }
    let rest = &token[start..];
    // Element token runs to the matching final '>'.
    let inner = rest.strip_suffix('>')?;
    if inner.is_empty() {
        return None;
    }
    Some(inner.to_string())
}
