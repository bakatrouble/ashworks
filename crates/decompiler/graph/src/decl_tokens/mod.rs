// SPDX-License-Identifier: LGPL-3.0-or-later
//! ABC -> IR conversion for AS3 script/class declarations:
//! resolutions against the constant pool feed
//! `Stmt::As3*` nodes printed by `ir/tokens/as3.rs`.
//! `items` keeps the slot/const printer-side bridge used
//! for `Stmt::TraitSlotConst`.

pub mod common;

pub mod method;
pub(super) mod signature_parts;

pub mod class;

pub mod class_decl;

pub mod pack;

pub mod pack_phases;

pub mod class_setup;

pub mod shadow;

pub mod items;

/// Trait instance initializer index (Java
/// `TRAIT_INSTANCE_INITIALIZER`).
pub const TRAIT_INSTANCE_INITIALIZER: i32 = -1;

/// Trait class initializer index (Java
/// `TRAIT_CLASS_INITIALIZER`).
pub const TRAIT_CLASS_INITIALIZER: i32 = -2;

/// Trait script initializer index (Java
/// `TRAIT_SCRIPT_INITIALIZER`).
pub const TRAIT_SCRIPT_INITIALIZER: i32 = -3;

/// Trait unknown index (Java `TRAIT_UNKNOWN`).
pub const TRAIT_UNKNOWN: i32 = -4;

/// Metadata name skipped by `getMetaData`.
pub const METADATA_DEFINITION: &str = "__go_to_definition_help";

/// Metadata name skipped by `getMetaData`.
pub const METADATA_CTOR_DEFINITION: &str = "__go_to_ctor_definition_help";

/// Trait category filter (Java `Class[]`
/// traitTypes varargs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraitKindFilter {
    /// Slot/const traits.
    SlotConst,
    /// Method/getter/setter traits.
    MethodGetterSetter,
    /// Function traits.
    Function,
    /// Class traits.
    Class,
}
