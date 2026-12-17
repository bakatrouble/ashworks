// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of the `flash/abc/usages/multinames`
//! usage classes as one record enum over in-tree
//! `abc` records (Java: `MultinameUsage` hierarchy —
//! `ClassNameMultinameUsage`, `SuperClassMultinameUsage`,
//! `SuperInterfaceMultinameUsage`, `TraitMultinameUsage`
//! (`ConstVarName/Type`, `MethodName/Params/ReturnType/Body`
//! via `MethodMultinameUsage`), `TypeNameMultinameUsage`).
//!
//! Documented deviations:
//! - The ABC reference is not stored (the detector
//!   works over one `&Abc`); `traits` containers are
//!   replaced by the trait-index/kind fields the
//!   `collides` checks read.
//! - `equals` is structural over all fields (Java
//!   compares class + index + selected fields).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::usages::usage::Usage;

/// Traits type: class (static) traits (Java
/// `TraitMultinameUsage.TRAITS_TYPE_CLASS`).
pub const TRAITS_TYPE_CLASS: i32 = 1;
/// Traits type: instance traits (Java
/// `TRAITS_TYPE_INSTANCE`).
pub const TRAITS_TYPE_INSTANCE: i32 = 2;
/// Traits type: script traits (Java
/// `TRAITS_TYPE_SCRIPT`).
pub const TRAITS_TYPE_SCRIPT: i32 = 3;

// Namespace kinds used by sameMultinameName
// (Java Namespace.KIND_*).
const KIND_NAMESPACE: i32 = 8;
const KIND_PACKAGE: i32 = 22;
const KIND_PACKAGE_INTERNAL: i32 = 23;

/// One multiname usage context (Java usage classes).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MultinameUsage {
    /// Java `ClassNameMultinameUsage`.
    ClassName {
        /// Multiname index.
        multiname_index: usize,
        /// Class index.
        class_index: usize,
        /// Script index.
        script_index: i32,
    },
    /// Java `SuperClassMultinameUsage`.
    SuperClass {
        /// Multiname index.
        multiname_index: usize,
        /// Class index.
        class_index: usize,
        /// Script index.
        script_index: i32,
    },
    /// Java `SuperInterfaceMultinameUsage`.
    SuperInterface {
        /// Multiname index.
        multiname_index: usize,
        /// Class index.
        class_index: usize,
        /// Script index.
        script_index: i32,
    },
    /// Java `ConstVarNameMultinameUsage`.
    ConstVarName {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
    },
    /// Java `ConstVarTypeMultinameUsage`.
    ConstVarType {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
    },
    /// Java `MethodNameMultinameUsage` (`trait_kind`
    /// is the trait tag Java compares as `kindType`).
    MethodName {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
        /// Trait kind tag (method/getter/setter).
        trait_kind: u8,
    },
    /// Java `MethodParamsMultinameUsage`.
    MethodParams {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
        /// Is initializer.
        is_initializer: bool,
    },
    /// Java `MethodReturnTypeMultinameUsage`.
    MethodReturnType {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
        /// Is initializer.
        is_initializer: bool,
    },
    /// Java `MethodBodyMultinameUsage`.
    MethodBody {
        /// Multiname index.
        multiname_index: usize,
        /// Script index.
        script_index: i32,
        /// Class index (-1 = script).
        class_index: i32,
        /// Trait position.
        trait_index: usize,
        /// Traits type.
        traits_type: i32,
        /// Parent trait index.
        parent_trait_index: i32,
        /// Is initializer.
        is_initializer: bool,
    },
    /// Java `TypeNameMultinameUsage`.
    TypeName {
        /// Multiname index.
        multiname_index: usize,
        /// Typename index referencing it.
        typename_index: usize,
        /// Script index.
        script_index: i32,
    },
}

impl Usage for MultinameUsage {
    /// Java `Usage.getIndex` (= multiname index).
    fn get_index(&self) -> usize {
        self.multiname_index()
    }

    /// Java `MultinameUsage.getKind`.
    fn get_kind(&self) -> &'static str {
        "multiname"
    }
}

impl MultinameUsage {
    /// Multiname index (Java `getMultinameIndex` /
    /// `Usage.getIndex`).
    #[must_use]
    pub fn multiname_index(&self) -> usize {
        match self {
            Self::ClassName {
                multiname_index, ..
            }
            | Self::SuperClass {
                multiname_index, ..
            }
            | Self::SuperInterface {
                multiname_index, ..
            }
            | Self::ConstVarName {
                multiname_index, ..
            }
            | Self::ConstVarType {
                multiname_index, ..
            }
            | Self::MethodName {
                multiname_index, ..
            }
            | Self::MethodParams {
                multiname_index, ..
            }
            | Self::MethodReturnType {
                multiname_index, ..
            }
            | Self::MethodBody {
                multiname_index, ..
            }
            | Self::TypeName {
                multiname_index, ..
            } => *multiname_index,
        }
    }

    /// Script index (Java `getScriptIndex`).
    #[must_use]
    pub fn script_index(&self) -> i32 {
        match self {
            Self::ClassName { script_index, .. }
            | Self::SuperClass { script_index, .. }
            | Self::SuperInterface { script_index, .. }
            | Self::ConstVarName { script_index, .. }
            | Self::ConstVarType { script_index, .. }
            | Self::MethodName { script_index, .. }
            | Self::MethodParams { script_index, .. }
            | Self::MethodReturnType { script_index, .. }
            | Self::MethodBody { script_index, .. }
            | Self::TypeName { script_index, .. } => *script_index,
        }
    }

    /// Class index for inside-class usages (Java
    /// `InsideClassMultinameUsageInterface.getClassIndex`;
    /// `None` for `TypeName` usages).
    #[must_use]
    pub fn inside_class_index(&self) -> Option<i32> {
        match self {
            Self::ClassName { class_index, .. }
            | Self::SuperClass { class_index, .. }
            | Self::SuperInterface { class_index, .. } => {
                Some(i32::try_from(*class_index).unwrap_or(i32::MAX))
            }
            Self::ConstVarName { class_index, .. }
            | Self::ConstVarType { class_index, .. }
            | Self::MethodName { class_index, .. }
            | Self::MethodParams { class_index, .. }
            | Self::MethodReturnType { class_index, .. }
            | Self::MethodBody { class_index, .. } => Some(*class_index),
            Self::TypeName { .. } => None,
        }
    }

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
    use abc::constant_pool::Multiname;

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
