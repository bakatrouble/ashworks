// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser`: the AS2 source parser
//! items (`script`) and the pcode (FlasmAsm) lexer/parser
//! (`pcode`). The script text parser itself is deferred
//! (AS2 source generation consumes `genco-as2`).

/// P-code lexer/parser (Java `parser/pcode`).
pub mod pcode;
/// Parser script items (Java `parser/script`).
pub mod script;
