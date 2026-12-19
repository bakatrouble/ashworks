//! Conversions between the structured model and
//! `swf::avm2::types::AbcFile` (the `swf` crate's structured ABC).
//!
//! Lossless for everything the `swf` types can express. Known
//! non-round-tripping fields (documented, never silently invented):
//! - Decimal pools: `swf` 0.5 pools have no decimal section, so a
//!   model with decimal entries fails [`Abc::to_swf_abc`] with a
//!   conversion error instead of dropping them.
//! - Instance flag bits outside sealed/final/interface/protected
//!   and trait kind reserved bits have no `swf` counterpart.
//! - `Undefined`/`True`/`False`/`Null` defaults carry no index in
//!   `swf`; their wire index normalizes to the kind value.
//! - An empty trait metadata list under a set metadata flag
//!   collapses to no metadata (flag recomputed from the list).
//! - `Method.body` back-pointers are derived (first body wins);
//!   parsing ignores them, the bodies list is authoritative.
//! - Double NaN payloads travel as `f64` values (no arithmetic is
//!   performed; signaling-NaN quieting is platform-dependent).

use super::{Error, Trait};
use crate::constant_pool::{ConstantPool as AbcPool, Multiname as AbcMultiname};
use swf::avm2::types::{
    ConstantPool as SwfPool, DefaultValue, Index, Multiname as SwfMultiname,
    Namespace as SwfNamespace, Trait as SwfTrait, TraitKind,
};

pub(super) fn conv_err(text: impl Into<String>) -> Error {
    Error::Conversion(text.into())
}

fn drop_dummy<T: Clone>(v: &[T]) -> Vec<T> {
    if v.is_empty() {
        Vec::new()
    } else {
        v[1..].to_vec()
    }
}

fn with_dummy<T>(mut v: Vec<T>, dummy: T) -> Vec<T> {
    if v.is_empty() {
        v
    } else {
        let mut out = vec![dummy];
        out.append(&mut v);
        out
    }
}

pub(super) fn default_from_pair(value: u32, kind: u8) -> Result<DefaultValue, Error> {
    Ok(match kind {
        0x00 => DefaultValue::Undefined,
        0x01 => DefaultValue::String(Index::new(value)),
        0x03 => DefaultValue::Int(Index::new(value)),
        0x04 => DefaultValue::Uint(Index::new(value)),
        0x05 => DefaultValue::Private(Index::new(value)),
        0x06 => DefaultValue::Double(Index::new(value)),
        0x08 => DefaultValue::Namespace(Index::new(value)),
        0x0a => DefaultValue::False,
        0x0b => DefaultValue::True,
        0x0c => DefaultValue::Null,
        0x16 => DefaultValue::Package(Index::new(value)),
        0x17 => DefaultValue::PackageInternal(Index::new(value)),
        0x18 => DefaultValue::Protected(Index::new(value)),
        0x19 => DefaultValue::Explicit(Index::new(value)),
        0x1a => DefaultValue::StaticProtected(Index::new(value)),
        other => return Err(conv_err(format!("bad default value kind 0x{other:02x}"))),
    })
}

pub(super) fn default_to_pair(dv: DefaultValue) -> (u32, u8) {
    match dv {
        DefaultValue::Undefined => (0, 0x00),
        DefaultValue::String(i) => (i.as_u30(), 0x01),
        DefaultValue::Int(i) => (i.as_u30(), 0x03),
        DefaultValue::Uint(i) => (i.as_u30(), 0x04),
        DefaultValue::Private(i) => (i.as_u30(), 0x05),
        DefaultValue::Double(i) => (i.as_u30(), 0x06),
        DefaultValue::Namespace(i) => (i.as_u30(), 0x08),
        DefaultValue::False => (0x0a, 0x0a),
        DefaultValue::True => (0x0b, 0x0b),
        DefaultValue::Null => (0x0c, 0x0c),
        DefaultValue::Package(i) => (i.as_u30(), 0x16),
        DefaultValue::PackageInternal(i) => (i.as_u30(), 0x17),
        DefaultValue::Protected(i) => (i.as_u30(), 0x18),
        DefaultValue::Explicit(i) => (i.as_u30(), 0x19),
        DefaultValue::StaticProtected(i) => (i.as_u30(), 0x1a),
    }
}

fn trait_value_to_swf(t: &Trait) -> Result<Option<DefaultValue>, Error> {
    if t.value == 0 {
        Ok(None)
    } else {
        Ok(Some(default_from_pair(t.value, t.value_kind)?))
    }
}

pub(super) fn trait_to_swf(t: &Trait) -> Result<SwfTrait, Error> {
    let kind = match t.tag() {
        0x00 => TraitKind::Slot {
            slot_id: t.slot_or_disp,
            type_name: Index::new(t.type_or_target),
            value: trait_value_to_swf(t)?,
        },
        0x06 => TraitKind::Const {
            slot_id: t.slot_or_disp,
            type_name: Index::new(t.type_or_target),
            value: trait_value_to_swf(t)?,
        },
        0x01 => TraitKind::Method {
            disp_id: t.slot_or_disp,
            method: Index::new(t.type_or_target),
        },
        0x02 => TraitKind::Getter {
            disp_id: t.slot_or_disp,
            method: Index::new(t.type_or_target),
        },
        0x03 => TraitKind::Setter {
            disp_id: t.slot_or_disp,
            method: Index::new(t.type_or_target),
        },
        0x04 => TraitKind::Class {
            slot_id: t.slot_or_disp,
            class: Index::new(t.type_or_target),
        },
        0x05 => TraitKind::Function {
            slot_id: t.slot_or_disp,
            function: Index::new(t.type_or_target),
        },
        tag => return Err(conv_err(format!("bad trait tag {tag}"))),
    };
    Ok(SwfTrait {
        name: Index::new(t.name),
        kind,
        metadata: t
            .metadata
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(Index::new)
            .collect(),
        is_final: t.is_final(),
        is_override: t.is_override(),
    })
}

pub(super) fn trait_from_swf(t: &SwfTrait) -> Trait {
    let (tag, slot_or_disp, type_or_target, value, value_kind) = match &t.kind {
        TraitKind::Slot {
            slot_id,
            type_name,
            value,
        }
        | TraitKind::Const {
            slot_id,
            type_name,
            value,
        } => {
            let (v, k) = value.map_or((0, 0), default_to_pair);
            let tag = if matches!(t.kind, TraitKind::Slot { .. }) {
                0x00
            } else {
                0x06
            };
            (tag, *slot_id, type_name.as_u30(), v, k)
        }
        TraitKind::Method { disp_id, method } => (0x01, *disp_id, method.as_u30(), 0, 0),
        TraitKind::Getter { disp_id, method } => (0x02, *disp_id, method.as_u30(), 0, 0),
        TraitKind::Setter { disp_id, method } => (0x03, *disp_id, method.as_u30(), 0, 0),
        TraitKind::Class { slot_id, class } => (0x04, *slot_id, class.as_u30(), 0, 0),
        TraitKind::Function { slot_id, function } => (0x05, *slot_id, function.as_u30(), 0, 0),
    };
    let mut kind = tag;
    if t.is_final {
        kind |= 0x10;
    }
    if t.is_override {
        kind |= 0x20;
    }
    if !t.metadata.is_empty() {
        kind |= 0x40;
    }
    Trait {
        name: t.name.as_u30(),
        kind,
        slot_or_disp,
        type_or_target,
        value,
        value_kind,
        metadata: if t.metadata.is_empty() {
            None
        } else {
            Some(t.metadata.iter().map(Index::as_u30).collect())
        },
    }
}

fn multiname_to_swf(mn: &AbcMultiname) -> SwfMultiname {
    match mn {
        AbcMultiname::QName { ns, name } => SwfMultiname::QName {
            namespace: Index::new(*ns),
            name: Index::new(*name),
        },
        AbcMultiname::QNameA { ns, name } => SwfMultiname::QNameA {
            namespace: Index::new(*ns),
            name: Index::new(*name),
        },
        AbcMultiname::RTQName { name } => SwfMultiname::RTQName {
            name: Index::new(*name),
        },
        AbcMultiname::RTQNameA { name } => SwfMultiname::RTQNameA {
            name: Index::new(*name),
        },
        AbcMultiname::RTQNameL => SwfMultiname::RTQNameL,
        AbcMultiname::RTQNameLA => SwfMultiname::RTQNameLA,
        AbcMultiname::Multiname { name, ns_set } => SwfMultiname::Multiname {
            namespace_set: Index::new(*ns_set),
            name: Index::new(*name),
        },
        AbcMultiname::MultinameA { name, ns_set } => SwfMultiname::MultinameA {
            namespace_set: Index::new(*ns_set),
            name: Index::new(*name),
        },
        AbcMultiname::MultinameL { ns_set } => SwfMultiname::MultinameL {
            namespace_set: Index::new(*ns_set),
        },
        AbcMultiname::MultinameLA { ns_set } => SwfMultiname::MultinameLA {
            namespace_set: Index::new(*ns_set),
        },
        AbcMultiname::TypeName { name, params } => SwfMultiname::TypeName {
            base_type: Index::new(*name),
            parameters: params.iter().map(|p| Index::new(*p)).collect(),
        },
    }
}

fn multiname_from_swf(mn: &SwfMultiname) -> AbcMultiname {
    match mn {
        SwfMultiname::QName { namespace, name } => AbcMultiname::QName {
            ns: namespace.as_u30(),
            name: name.as_u30(),
        },
        SwfMultiname::QNameA { namespace, name } => AbcMultiname::QNameA {
            ns: namespace.as_u30(),
            name: name.as_u30(),
        },
        SwfMultiname::RTQName { name } => AbcMultiname::RTQName {
            name: name.as_u30(),
        },
        SwfMultiname::RTQNameA { name } => AbcMultiname::RTQNameA {
            name: name.as_u30(),
        },
        SwfMultiname::RTQNameL => AbcMultiname::RTQNameL,
        SwfMultiname::RTQNameLA => AbcMultiname::RTQNameLA,
        SwfMultiname::Multiname {
            namespace_set,
            name,
        } => AbcMultiname::Multiname {
            name: name.as_u30(),
            ns_set: namespace_set.as_u30(),
        },
        SwfMultiname::MultinameA {
            namespace_set,
            name,
        } => AbcMultiname::MultinameA {
            name: name.as_u30(),
            ns_set: namespace_set.as_u30(),
        },
        SwfMultiname::MultinameL { namespace_set } => AbcMultiname::MultinameL {
            ns_set: namespace_set.as_u30(),
        },
        SwfMultiname::MultinameLA { namespace_set } => AbcMultiname::MultinameLA {
            ns_set: namespace_set.as_u30(),
        },
        SwfMultiname::TypeName {
            base_type,
            parameters,
        } => AbcMultiname::TypeName {
            name: base_type.as_u30(),
            params: parameters.iter().map(Index::as_u30).collect(),
        },
    }
}

fn namespace_to_swf(kind: u8, name: u32) -> Result<SwfNamespace, Error> {
    let i = Index::new(name);
    Ok(match kind {
        0x08 => SwfNamespace::Namespace(i),
        0x16 => SwfNamespace::Package(i),
        0x17 => SwfNamespace::PackageInternal(i),
        0x18 => SwfNamespace::Protected(i),
        0x19 => SwfNamespace::Explicit(i),
        0x1a => SwfNamespace::StaticProtected(i),
        0x05 => SwfNamespace::Private(i),
        other => return Err(conv_err(format!("bad namespace kind 0x{other:02x}"))),
    })
}

fn namespace_from_swf(ns: SwfNamespace) -> (u8, u32) {
    match ns {
        SwfNamespace::Namespace(i) => (0x08, i.as_u30()),
        SwfNamespace::Package(i) => (0x16, i.as_u30()),
        SwfNamespace::PackageInternal(i) => (0x17, i.as_u30()),
        SwfNamespace::Protected(i) => (0x18, i.as_u30()),
        SwfNamespace::Explicit(i) => (0x19, i.as_u30()),
        SwfNamespace::StaticProtected(i) => (0x1a, i.as_u30()),
        SwfNamespace::Private(i) => (0x05, i.as_u30()),
    }
}

pub(super) fn pool_to_swf(pool: &AbcPool) -> Result<SwfPool, Error> {
    let mut namespaces = Vec::new();
    for (kind, name) in drop_dummy(&pool.namespaces) {
        namespaces.push(namespace_to_swf(kind, name)?);
    }
    Ok(SwfPool {
        ints: drop_dummy(&pool.ints),
        uints: drop_dummy(&pool.uints),
        doubles: drop_dummy(&pool.doubles)
            .into_iter()
            .map(f64::from_bits)
            .collect(),
        strings: drop_dummy(&pool.strings),
        namespaces,
        namespace_sets: drop_dummy(&pool.ns_sets)
            .into_iter()
            .map(|set| set.into_iter().map(Index::new).collect())
            .collect(),
        multinames: drop_dummy(&pool.multinames)
            .iter()
            .map(multiname_to_swf)
            .collect(),
    })
}

pub(super) fn pool_from_swf(pool: &SwfPool) -> AbcPool {
    AbcPool {
        ints: with_dummy(pool.ints.clone(), 0),
        uints: with_dummy(pool.uints.clone(), 0),
        doubles: with_dummy(pool.doubles.iter().map(|d| d.to_bits()).collect(), 0),
        decimals: None,
        strings: with_dummy(pool.strings.clone(), Vec::new()),
        namespaces: with_dummy(
            pool.namespaces
                .iter()
                .copied()
                .map(namespace_from_swf)
                .collect(),
            (0, 0),
        ),
        ns_sets: with_dummy(
            pool.namespace_sets
                .iter()
                .map(|set| set.iter().map(Index::as_u30).collect())
                .collect(),
            Vec::new(),
        ),
        multinames: with_dummy(
            pool.multinames.iter().map(multiname_from_swf).collect(),
            AbcMultiname::QName { ns: 0, name: 0 },
        ),
    }
}
