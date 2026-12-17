// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser`: the AS2 source parser
//! items. Only the `script` item classes needed by the
//! decompiler model are ported so far; the text parser
//! itself is deferred (AS2 source generation consumes
//! `genco-as2`).

/// Parser script items (Java `parser/script`).
pub mod script;
