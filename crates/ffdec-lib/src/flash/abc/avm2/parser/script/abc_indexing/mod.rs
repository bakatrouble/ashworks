// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.parser.script.AbcIndexing`
//! over in-tree `ash_abc_core::structured::Abc` records
//! (split into `types` + `index` + `lookup` +
//! `class_traits` for the layout limit).
//!
//! Documented deviations from the Java model:
//! - Parent types and trait return types are
//!   `TypeRef` values instead of `GraphTargetItem`
//!   instances; the Java `FUNCTION` type item maps
//!   to `TypeRef::Function`, `UNBOUNDED` to
//!   `TypeRef::Unbounded`, `UNKNOWN` to
//!   `TypeRef::Unknown`, a null-item typename
//!   param to `TypeRef::Null`, and a private-ns
//!   type item to `TypeRef::Private`.
//! - `deleted` flags do not exist on in-tree
//!   records, so the corresponding skips are
//!   absent.
//! - Class keys carry the ABC position and script
//!   index directly (Java `ClassDef` keys on the
//!   no-namespace type plus the derived package);
//!   package-map derivation splits the type name.
//! - `removeAbc` position remapping drops
//!   ambiguous records and parent links into the
//!   removed ABC (see `refresh`).

pub mod build;
pub mod class_traits;
pub mod index;
pub mod lookup;
pub mod lookup_types;
pub mod multiname_type;
pub mod refresh;
pub mod types;

pub use index::AbcIndexing;
pub use multiname_type::{is_cyclic_type_name, multiname_to_type};
pub use types::{
    ClassDefKey, ClassIndexRec, KIND_NAMESPACE, KIND_PACKAGE, KIND_PACKAGE_INTERNAL, KIND_PRIVATE,
    KIND_PROTECTED, KIND_STATIC_PROTECTED, PropertyDef, PropertyNsDef, TraitIndexRec, TypeRef,
};
