// SPDX-License-Identifier: LGPL-3.0-or-later
//! Key/record types for `AbcIndexing` (see
//! `super` module doc for the split).

use std::collections::HashSet;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::graph::dotted_chain::DottedChain;

/// Namespace kinds (Java `Namespace.KIND_*`).
pub const KIND_NAMESPACE: i32 = 8;
/// Private namespace kind.
pub const KIND_PRIVATE: i32 = 5;
/// Package namespace kind.
pub const KIND_PACKAGE: i32 = 22;
/// Package-internal namespace kind.
pub const KIND_PACKAGE_INTERNAL: i32 = 23;
/// Protected namespace kind.
pub const KIND_PROTECTED: i32 = 24;
/// Static-protected namespace kind.
pub const KIND_STATIC_PROTECTED: i32 = 26;

/// Trait type reference (Java `GraphTargetItem`
/// type slot in `TraitIndex`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeRef {
    /// Java `TypeItem.UNBOUNDED`.
    Unbounded,
    /// Java `TypeItem.UNKNOWN` (`"--UNKNOWN--"`),
    /// the `findPropertyTypeOrCallType` miss value.
    Unknown,
    /// Java `NullAVM2Item` (typename param 0).
    Null,
    /// A multiname index into the entry's ABC.
    Multiname(u32),
    /// A multiname index whose namespace is
    /// private (Java `new TypeItem(name, "ns:<idx>")`;
    /// the namespace index is recoverable from the
    /// owning ABC pool).
    Private(u32),
    /// Java `ApplyTypeAVM2Item` over a base type.
    ApplyType {
        /// Base (object) type.
        base: Box<TypeRef>,
        /// Type parameters.
        params: Vec<TypeRef>,
    },
    /// Java `new TypeItem(DottedChain.FUNCTION)`.
    Function,
}

/// Property key (Java `PropertyDef`): name +
/// parent type + optional retained namespace
/// (ctor filtering retained: kinds
/// package/package-internal/protected/
/// static-protected/namespace drop the index).
/// Equality/hash follow Java `equals`/`hashCode`
/// (AbcIndexing.java:239-274): the owning ABC
/// (`abc_pos`) is NOT part of the key.
#[derive(Debug, Clone)]
pub struct PropertyDef {
    /// Property name (Java `propName`).
    pub prop_name: String,
    /// Parent type full name (Java `parent`
    /// item rendered as dotted chain; `"*"` for
    /// the unbounded parent).
    pub parent_name: String,
    /// Namespace string (Java `propNsString`;
    /// always `None` from the indexed ctor).
    pub prop_ns_string: Option<String>,
    /// Retained namespace index (Java
    /// `propNsIndex`).
    pub prop_ns_index: i32,
    /// Namespace kind (Java `propNsKind`; stays
    /// -1 from both Java constructors).
    pub prop_ns_kind: i32,
    /// Owning ABC position (Java `abc` when
    /// the namespace index is retained).
    pub abc_pos: Option<usize>,
}

impl PropertyDef {
    /// Indexed constructor (Java
    /// `(String, GraphTargetItem, ABC, int)`).
    #[must_use]
    pub fn new(
        prop_name: String,
        parent_name: String,
        abc_pos: Option<usize>,
        prop_ns_index: i32,
        ns_kind: i32,
    ) -> Self {
        let retained = abc_pos.is_some()
            && prop_ns_index > 0
            && !matches!(
                ns_kind,
                KIND_PACKAGE
                    | KIND_PACKAGE_INTERNAL
                    | KIND_PROTECTED
                    | KIND_STATIC_PROTECTED
                    | KIND_NAMESPACE
            );
        Self {
            prop_name,
            parent_name,
            prop_ns_string: None,
            prop_ns_index: if retained { prop_ns_index } else { 0 },
            prop_ns_kind: -1,
            abc_pos: if retained { abc_pos } else { None },
        }
    }

    /// String-namespace constructor (Java
    /// `(String, GraphTargetItem, String, int)`;
    /// all upstream assignments are commented
    /// out, so the result is the bare key).
    #[must_use]
    pub fn with_ns_string(prop_name: String, parent_name: String) -> Self {
        Self {
            prop_name,
            parent_name,
            prop_ns_string: None,
            prop_ns_index: 0,
            prop_ns_kind: -1,
            abc_pos: None,
        }
    }

    /// Property name (Java `getPropertyName`).
    #[must_use]
    pub fn get_property_name(&self) -> &str {
        &self.prop_name
    }

    /// Namespace string (Java `getPropNsString`).
    #[must_use]
    pub fn get_prop_ns_string(&self) -> Option<&str> {
        self.prop_ns_string.as_deref()
    }
}

impl PartialEq for PropertyDef {
    /// Java `equals` (AbcIndexing.java:250-274).
    fn eq(&self, other: &Self) -> bool {
        self.prop_ns_index == other.prop_ns_index
            && self.prop_ns_kind == other.prop_ns_kind
            && self.prop_name == other.prop_name
            && self.prop_ns_string == other.prop_ns_string
            && self.parent_name == other.parent_name
    }
}

impl Eq for PropertyDef {}

impl std::hash::Hash for PropertyDef {
    /// Java-field-set hash (AbcIndexing.java:239-247
    /// field selection; Rust `Hash` values differ).
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.prop_name.hash(state);
        self.parent_name.hash(state);
        self.prop_ns_string.hash(state);
        self.prop_ns_index.hash(state);
        self.prop_ns_kind.hash(state);
    }
}

impl std::fmt::Display for PropertyDef {
    /// Java `toString` (AbcIndexing.java:165-167).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.parent_name, self.prop_name)?;
        if self.prop_ns_index > 0 {
            write!(f, "[ns:{}]", self.prop_ns_index)?;
        }
        if let Some(ns) = &self.prop_ns_string {
            write!(f, "[ns: {ns}]")?;
        }
        Ok(())
    }
}

/// Namespace property key (Java
/// `PropertyNsDef`; namespace index retained
/// only for private namespaces).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PropertyNsDef {
    /// Property name (Java `propName`, with
    /// suffix rendering).
    pub prop_name: String,
    /// Namespace chain text (Java `ns`).
    pub ns_name: String,
    /// Retained namespace index (private only).
    pub prop_ns_index: i32,
    /// Owning ABC position (private only).
    pub abc_pos: Option<usize>,
}

impl PropertyNsDef {
    /// Indexed constructor (Java
    /// `(String, DottedChain, ABC, int)`).
    #[must_use]
    pub fn new(
        prop_name: String,
        ns_name: String,
        abc_pos: Option<usize>,
        ns_index: i32,
        ns_kind: i32,
    ) -> Self {
        let retained = abc_pos.is_some() && ns_index > 0 && ns_kind == KIND_PRIVATE;
        Self {
            prop_name,
            ns_name,
            prop_ns_index: if retained { ns_index } else { 0 },
            abc_pos: if retained { abc_pos } else { None },
        }
    }

    /// Property name (Java `getPropertyName`).
    #[must_use]
    pub fn get_property_name(&self) -> &str {
        &self.prop_name
    }
}

impl std::fmt::Display for PropertyNsDef {
    /// Java `toString` (AbcIndexing.java:304-306).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.ns_name, self.prop_name)?;
        if self.prop_ns_index > 0 {
            write!(f, "[ns:{}]", self.prop_ns_index)?;
        }
        Ok(())
    }
}

/// One indexed trait (Java `TraitIndex`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitIndexRec {
    /// The trait (Java `trait`).
    pub trait_: Trait,
    /// Owning ABC position (Java `abc`).
    pub abc_pos: usize,
    /// Declared type (Java `returnType`).
    pub return_type: TypeRef,
    /// Call return type (Java `callReturnType`).
    pub call_return_type: TypeRef,
    /// Slot/const default `(value_index,
    /// value_kind)` (Java `ValueKind`).
    pub value: Option<(u32, u8)>,
    /// Parent (object) multiname index (Java
    /// `objType`; 0 for script traits).
    pub obj_type_multiname: u32,
    /// Script index (Java `scriptIndex`).
    pub script_index: i32,
}

/// Class map key (Java `ClassDef`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClassDefKey {
    /// Class type full name.
    pub type_name: String,
    /// Owning ABC position.
    pub abc_pos: usize,
    /// Script index (`None` = Java `null`).
    pub script_index: Option<i32>,
}

/// Indexed class (Java `ClassIndex`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassIndexRec {
    /// Class-info index (Java `index`).
    pub index: usize,
    /// Owning ABC position (Java `abc`).
    pub abc_pos: usize,
    /// Parent class (Java `parent`), as
    /// `(abc_pos, class index)`.
    pub parent: Option<(usize, usize)>,
    /// Script index (Java `scriptIndex`).
    pub script_index: Option<i32>,
}

/// Type name for a multiname index (Java
/// `multinameToType(...).fullTypeName`;
/// `"*"` for index 0 / unbounded).
pub(crate) fn type_name_of(pool: &Avm2ConstantPool, name_index: u32) -> String {
    if name_index == 0 {
        return String::from("*");
    }
    let index = i32::try_from(name_index).unwrap_or(0);
    let chain: DottedChain = pool.multiname_get_name_with_namespace(index, &HashSet::new(), true);
    chain.to_string()
}

/// Cyclic-typename check (Java
/// `Multiname.checkCyclicTypeNameSub`,
/// Multiname.java:358-379; the per-index flag
/// Java maintains on decode is recomputed with a
/// fresh visited set, matching
/// `checkTypeNameCyclic`'s call shape). The
/// visited set is shared across the qname/params
/// recursion and never pruned (upstream quirk
/// preserved).
#[must_use]
pub fn is_cyclic_type_name(pool: &Avm2ConstantPool, name_index: i32) -> bool {
    fn check_sub(pool: &Avm2ConstantPool, name_index: i32, visited: &mut HashSet<i32>) -> bool {
        use abc::constant_pool::Multiname;

        if name_index >= pool.get_multiname_count() {
            return false;
        }
        let Some(multiname) = pool.get_multiname(name_index) else {
            return false;
        };
        if let Multiname::TypeName { name, params } = multiname {
            if visited.contains(&name_index) {
                return true;
            }
            visited.insert(name_index);
            let qname_index = i32::try_from(*name).unwrap_or(0);
            if check_sub(pool, qname_index, visited) {
                return true;
            }
            for param in params {
                let param_index = i32::try_from(*param).unwrap_or(0);
                if check_sub(pool, param_index, visited) {
                    return true;
                }
            }
        }
        false
    }

    check_sub(pool, name_index, &mut HashSet::new())
}

/// Multiname to type (Java
/// `AbcIndexing.multinameToType`,
/// AbcIndexing.java:1048-1079); `None` = Java
/// `null` (cyclic typename or a null base/param
/// result). An out-of-range index also yields
/// `None` (Java dereferences the null multiname
/// there; the port guards instead).
#[must_use]
#[allow(
    clippy::implicit_hasher,
    reason = "Java Set<String> usedDeobfuscations is the port HashSet"
)]
pub fn multiname_to_type(
    pool: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    m_index: i32,
) -> Option<TypeRef> {
    use abc::constant_pool::Multiname;

    let _ = used_deobfuscations;
    if m_index == 0 {
        return Some(TypeRef::Unbounded);
    }
    let multiname = pool.get_multiname(m_index)?;
    if is_cyclic_type_name(pool, m_index) {
        return None;
    }
    if let Multiname::TypeName { name, params } = multiname {
        let qname_index = i32::try_from(*name).unwrap_or(0);
        let obj = multiname_to_type(pool, used_deobfuscations, qname_index)?;
        let mut param_types = Vec::with_capacity(params.len());
        for param in params {
            let param_index = i32::try_from(*param).unwrap_or(0);
            let resolved = multiname_to_type(pool, used_deobfuscations, param_index)?;
            // Java replaces the param-0 result with a null item
            // after recursing (AbcIndexing.java:1067-1069).
            param_types.push(if param_index == 0 {
                TypeRef::Null
            } else {
                resolved
            });
        }
        return Some(TypeRef::ApplyType {
            base: Box::new(obj),
            params: param_types,
        });
    }
    let ns_index = pool.multiname_namespace_index(m_index);
    if ns_index != 0 && pool.namespace_kind(ns_index) == KIND_PRIVATE {
        return Some(TypeRef::Private(u32::try_from(m_index).unwrap_or(u32::MAX)));
    }
    Some(TypeRef::Multiname(
        u32::try_from(m_index).unwrap_or(u32::MAX),
    ))
}

/// Trait return type (Java AbcIndexing
/// `getTraitReturnType`, AbcIndexing.java:1104-1131).
/// A cyclic declared type maps Java's `null` return
/// to `Unbounded` (documented adaptation; the
/// non-null Java type slots are preserved).
pub(crate) fn trait_return_type(pool: &Avm2ConstantPool, abc: &Abc, trait_: &Trait) -> TypeRef {
    let empty = HashSet::new();
    let method_type = |index: u32| {
        i32::try_from(index)
            .ok()
            .and_then(|index| multiname_to_type(pool, &empty, index))
    };
    let method = || {
        abc.methods
            .get(usize::try_from(trait_.slot_or_disp).unwrap_or(usize::MAX))
    };
    match trait_.tag() {
        // TraitSlotConst
        0 | 6 => {
            if trait_.type_or_target == 0 {
                TypeRef::Unbounded
            } else {
                method_type(trait_.type_or_target).unwrap_or(TypeRef::Unbounded)
            }
        }
        // TraitMethodGetterSetter plain method and
        // TraitFunction both yield FUNCTION.
        1 | 5 => TypeRef::Function,
        // Getter: the method return type.
        2 => method().map_or(TypeRef::Unbounded, |method| {
            method_type(method.return_type).unwrap_or(TypeRef::Unbounded)
        }),
        // Setter: the first parameter type.
        3 => match method() {
            Some(method) if !method.params.is_empty() => {
                method_type(method.params[0]).unwrap_or(TypeRef::Unbounded)
            }
            _ => TypeRef::Unbounded,
        },
        _ => TypeRef::Unbounded,
    }
}

/// Trait call return type (Java
/// `getTraitCallReturnType`, AbcIndexing.java:1081-1102).
pub(crate) fn trait_call_return_type(
    pool: &Avm2ConstantPool,
    abc: &Abc,
    trait_: &Trait,
) -> TypeRef {
    let empty = HashSet::new();
    let method_ret = |trait_: &Trait| {
        abc.methods
            .get(usize::try_from(trait_.slot_or_disp).unwrap_or(usize::MAX))
            .and_then(|method| {
                i32::try_from(method.return_type)
                    .ok()
                    .and_then(|index| multiname_to_type(pool, &empty, index))
            })
            .unwrap_or(TypeRef::Unbounded)
    };
    match trait_.tag() {
        // Plain method (getter/setter are unbounded
        // upstream) and function traits.
        1 | 5 => method_ret(trait_),
        _ => TypeRef::Unbounded,
    }
}
