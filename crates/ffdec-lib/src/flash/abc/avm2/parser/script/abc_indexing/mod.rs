// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.parser.script.AbcIndexing`
//! over in-tree `abc::structured::Abc` records
//! (split into `types` + `index` + `lookup` +
//! `class_traits` for the layout gate).
//!
//! Documented deviations from the Java model:
//! - Parent types and trait return types are
//!   multiname indices (`TypeRef`) instead of
//!   `GraphTargetItem` instances; the Java
//!   `FUNCTION` type item maps to
//!   `TypeRef::Function`, `UNBOUNDED` to
//!   `TypeRef::Unbounded`.
//! - `deleted` flags do not exist on in-tree
//!   records, so the corresponding skips are
//!   absent.
//! - `findProperty`'s protected-namespace
//!   search tail is deferred (see `lookup`).

pub mod build;
pub mod class_traits;
pub mod index;
pub mod lookup;
pub mod lookup_types;
pub mod types;

pub use index::AbcIndexing;
pub use types::{
    ClassDefKey, ClassIndexRec, KIND_NAMESPACE, KIND_PACKAGE, KIND_PACKAGE_INTERNAL, KIND_PRIVATE,
    KIND_PROTECTED, KIND_STATIC_PROTECTED, PropertyDef, PropertyNsDef, TraitIndexRec, TypeRef,
};
