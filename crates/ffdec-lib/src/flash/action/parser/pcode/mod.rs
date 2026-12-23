// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/pcode`: the AS1/2 pcode
//! (FlasmAsm) lexer and parser — `FlasmLexer.java`,
//! `ASMParser.java`, `ASMParsedSymbol.java`, `Label.java`.
//!
//! The generated JFlex DFA tables in `FlasmLexer.java`
//! are not ported; `flasm_lexer` is a hand-written scanner
//! implementing `lexers/actionscript_pcode.flex` directly
//! (see its module doc).

/// Action parse exception (Java
/// `parser/ActionParseException` + `ParseException`;
/// defined in `graph::action_parse_exception` with the
/// lexer data); re-exported here for the existing path.
pub use crate::graph::action_parse_exception;
/// Parsed symbol (Java `ASMParsedSymbol`; defined in
/// `graph::asm_parsed_symbol`); re-exported here.
pub use crate::graph::asm_parsed_symbol;
/// Parser driver (Java `ASMParser`).
pub mod asm_parser;
/// Lexer (Java `FlasmLexer`, hand-written from the
/// `.flex` spec; defined in `graph::flasm_lexer`);
/// re-exported here.
pub use crate::graph::flasm_lexer;
/// Label (Java `Label`).
pub mod label;

pub use action_parse_exception::ActionParseException;
pub use asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
pub use asm_parser::{ASMParser, SwfProfile};
pub use flasm_lexer::FlasmLexer;
pub use label::Label;
