// SPDX-License-Identifier: LGPL-3.0-or-later
//! `collides`/`sameMultinameName` of `MultinameUsage`
//! (split of `multinames` for the layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

use super::MultinameUsage;

// Namespace kinds used by sameMultinameName
// (Java Namespace.KIND_*).
const KIND_NAMESPACE: i32 = 8;
const KIND_PACKAGE: i32 = 22;
const KIND_PACKAGE_INTERNAL: i32 = 23;

impl MultinameUsage {
    /// Trait-context fields (Java
    /// `TraitMultinameUsage` getters), when trait-based.
    fn trait_context(&self) -> Option<(i32, i32, i32)> {
        match self {
            Self::ConstVarName {
                class_index,
                traits_type,
                parent_trait_index,
                ..
            }
            | Self::ConstVarType {
                class_index,
                traits_type,
                parent_trait_index,
                ..
            }
            | Self::MethodName {
                class_index,
                traits_type,
                parent_trait_index,
                ..
            } => Some((*class_index, *traits_type, *parent_trait_index)),
            _ => None,
        }
    }

    /// Whether this usage collides with `other` (Java
    /// `collides` per subclass over the single ABC).
    #[must_use]
    pub fn collides(&self, other: &Self, abc: &Abc) -> bool {
        match self {
            Self::ClassName { class_index, .. } => {
                if other.inside_class_index()
                    == Some(i32::try_from(*class_index).unwrap_or(i32::MAX))
                {
                    return false;
                }
                matches!(other, Self::ClassName { .. })
                    && same_multiname_name(self, other, true, abc)
            }
            Self::ConstVarName {
                class_index,
                traits_type,
                parent_trait_index,
                ..
            } => {
                if matches!(other, Self::ConstVarName { .. } | Self::MethodName { .. })
                    && other.trait_context()
                        == Some((*class_index, *traits_type, *parent_trait_index))
                {
                    return same_multiname_name(other, self, false, abc);
                }
                false
            }
            Self::MethodName {
                class_index,
                traits_type,
                parent_trait_index,
                trait_kind,
                ..
            } => {
                if matches!(other, Self::MethodName { .. } | Self::ConstVarName { .. })
                    && other.trait_context()
                        == Some((*class_index, *traits_type, *parent_trait_index))
                    && same_multiname_name(other, self, false, abc)
                {
                    if let Self::MethodName {
                        trait_kind: other_kind,
                        ..
                    } = other
                    {
                        // Java compares kindType of both traits.
                        if other_kind != trait_kind {
                            return false;
                        }
                    }
                    return true;
                }
                false
            }
            _ => false,
        }
    }
}

/// Whether two usages name the same multiname (Java
/// `MultinameUsage.sameMultinameName`,
/// MultinameUsage.java:69-116) over one ABC.
pub(crate) fn same_multiname_name(
    this: &MultinameUsage,
    other: &MultinameUsage,
    include_public: bool,
    abc: &Abc,
) -> bool {
    use ash_abc_core::constant_pool::Multiname;

    let pool = Avm2ConstantPool::new(Rc::new(abc.clone()));
    let empty: HashSet<String> = HashSet::new();
    let (Ok(this_index), Ok(other_index)) = (
        i32::try_from(this.multiname_index()),
        i32::try_from(other.multiname_index()),
    ) else {
        return false;
    };
    let (Some(this_m), Some(other_m)) = (
        pool.get_multiname(this_index),
        pool.get_multiname(other_index),
    ) else {
        return false;
    };
    let same_qname_kind = matches!(
        (this_m, other_m),
        (Multiname::QName { .. }, Multiname::QName { .. })
            | (Multiname::QNameA { .. }, Multiname::QNameA { .. })
    );
    if !same_qname_kind {
        return false;
    }
    let this_name = pool.multiname_get_name(this_index, &empty, &[], true, true);
    let other_name = pool.multiname_get_name(other_index, &empty, &[], true, true);
    if this_name != other_name {
        return false;
    }
    let this_ns = pool.multiname_namespace_index(this_index);
    let other_ns = pool.multiname_namespace_index(other_index);
    let this_kind = pool.namespace_kind(this_ns);
    let other_kind = pool.namespace_kind(other_ns);
    if this_kind == KIND_NAMESPACE && other_kind == KIND_NAMESPACE {
        return pool.namespace_name(this_ns) == pool.namespace_name(other_ns);
    }
    if this_kind == KIND_NAMESPACE || other_kind == KIND_NAMESPACE {
        return false;
    }
    if include_public
        && matches!(this_kind, KIND_PACKAGE | KIND_PACKAGE_INTERNAL)
        && matches!(other_kind, KIND_PACKAGE | KIND_PACKAGE_INTERNAL)
    {
        return pool.namespace_name(this_ns) == pool.namespace_name(other_ns);
    }
    if other.script_index() != this.script_index() {
        return false;
    }
    true
}
