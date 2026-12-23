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
