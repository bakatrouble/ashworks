// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/abc/avm2/deobfuscation`:
//! trap removers invoked from
//! `AVM2Code.removeTraps`.
//!
//! Documented deviations: all removers in the
//! upstream `removeTraps` sequence are ported
//! except the newer (non-Old) variants, which
//! Java does not call from `AVM2Code.removeTraps`.

pub mod deobfuscation_level;
pub mod get_set;
pub mod jumps;
pub mod push_false_if_false;
pub mod registers_old;
pub mod simple_old;
pub mod zero_jumps_null_pushes;

pub use deobfuscation_level::DeobfuscationLevel;
