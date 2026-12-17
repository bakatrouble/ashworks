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
//! - `collides`/`sameMultinameName` live in the
//!   `collides` submodule (layout-gate split).

pub mod collides;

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
}
