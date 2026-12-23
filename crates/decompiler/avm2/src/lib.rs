// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-avm2`: the AVM2 dialect crate of the FFDec
//! port (Java `flash.abc`): ABC parsing/model,
//! instructions, deobfuscation, trait conversion and
//! the AS3 script exporters, plus identifier
//! renaming and search. Depends on `ffdec-graph` and
//! `ffdec-swf`.

pub mod abc;
pub mod exporters;
pub mod identifiers_deobfuscation;
pub mod search;
pub mod swf_abc;
