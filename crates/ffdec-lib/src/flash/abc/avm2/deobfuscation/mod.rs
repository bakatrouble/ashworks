// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/abc/avm2/deobfuscation`:
//! trap removers invoked from
//! `AVM2Code.removeTraps`, plus the newer
//! (non-Old) variants Java does not call from
//! `AVM2Code.removeTraps` (GroupParts is
//! test-only upstream).

pub mod collision_fixer;
/// Deobfuscation level enum (defined in
/// `graph::deobfuscation_level`); re-exported here.
pub use crate::graph::deobfuscation_level;
pub mod deobfuscation_scope;
pub mod get_set;
pub mod get_set_walk;
pub mod group_parts;
pub mod jumps;
pub mod push_false_if_false;
pub mod register_search;
pub mod register_search_walk;
pub mod registers;
pub mod simple;
pub mod simple_walk;
pub mod zero_jumps_null_pushes;

pub use deobfuscation_level::DeobfuscationLevel;
pub use deobfuscation_scope::DeobfuscationScope;
