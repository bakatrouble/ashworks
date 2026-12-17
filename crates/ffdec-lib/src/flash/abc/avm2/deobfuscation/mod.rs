// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `flash/abc/avm2/deobfuscation`:
//! trap removers invoked from
//! `AVM2Code.removeTraps`.
//!
//! Documented deviations: `AVM2DeobfuscatorGetSet`,
//! `AVM2DeobfuscatorSimpleOld`, and
//! `AVM2DeobfuscatorRegistersOld` are
//! follow-up slices; `AVM2Code.remove_traps`
//! calls the landed removers only.

pub mod deobfuscation_level;
pub mod jumps;
pub mod push_false_if_false;
pub mod zero_jumps_null_pushes;

pub use deobfuscation_level::DeobfuscationLevel;
