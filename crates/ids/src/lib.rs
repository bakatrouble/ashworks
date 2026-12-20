//! `flex-ids`: shared compiler identity — interned [`Symbol`]s,
//! qualified names ([`QName`], [`PackageName`]), namespace-qualified
//! names ([`NsQualifiedName`]), and driver-assigned
//! [`FileId`]/[`UnitId`]/[`NodeId`] newtypes.
//!
//! Leaf crate: depends on `std` only. This is the foundation layer
//! of the ids programme: `flex-ids` sits below the parsers, semantics, ABC codecs and
//! every front end, so name identity has exactly one definition.
//!
//! Scope here: the types and parsers in this crate, with the
//! seven pre-existing dotted/colon name helpers ported onto them
//! at their call sites (strings remain at crate API boundaries).
//! AST use of these types (`Symbol` identifiers, `NodeId`
//! numbering, side tables) is future work and changes no
//! behavior here.

pub mod dep_kind;
pub mod ids;
pub mod ns_name;
pub mod qname;
#[cfg(feature = "serde")]
mod serde_impls;
pub mod symbol;

pub use dep_kind::DepKinds;
pub use ids::{FileId, NodeId, UnitId};
pub use ns_name::NsQualifiedName;
pub use qname::{
    ColonDisplay, DottedDisplay, PackageName, QName, VECTOR_COLON, VECTOR_DOTTED, VECTOR_PACKAGE,
};
pub use symbol::Symbol;
