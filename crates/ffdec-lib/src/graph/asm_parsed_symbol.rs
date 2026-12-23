// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/pcode/ASMParsedSymbol.java`:
//! one lexed pcode symbol (`pos`, `type`, `value`).
//!
//! Java `value` is an `Object`; the port types it as
//! [`AsmSymbolValue`] over the same runtime kinds the lexer
//! produces (Java `Long`/`Float`/`Double`/`Boolean`/`String`/
//! `RegisterNumber`/`ConstantIndex`, the `Null.INSTANCE` /
//! `Undefined.INSTANCE` singletons — the port's
//! `EcmaValue::Null`/`Undefined` domain values — and Java
//! `null` for valueless symbols).

use crate::graph::action_model::push_value::{ConstantIndex, RegisterNumber};

/// Symbol value (Java `Object value`).
#[derive(Debug, Clone, PartialEq)]
pub enum AsmSymbolValue {
    /// No value (Java `null`).
    None,
    /// String / identifier / instruction-name / label / comment
    /// text (Java `String`).
    Str(String),
    /// Integer literal (Java `Long`).
    Integer(i64),
    /// Float literal (Java `Float`).
    Float(f32),
    /// Double literal (Java `Double`).
    Double(f64),
    /// Boolean literal (Java `Boolean`).
    Bool(bool),
    /// Register operand (Java `RegisterNumber`).
    Register(RegisterNumber),
    /// Constant-pool operand (Java `ConstantIndex`).
    Constant(ConstantIndex),
    /// Null literal (Java `Null.INSTANCE`).
    Null,
    /// Undefined literal (Java `Undefined.INSTANCE`).
    Undefined,
}

impl AsmSymbolValue {
    /// Java `Object.toString` form (Java
    /// `ASMParsedSymbol.toString` concatenates the value):
    /// null prints `null`, the null/undefined singletons
    /// print `null`/`undefined` (`Null.java`/`Undefined.java`
    /// `toString`), registers print their name-or-`register<N>`
    /// form. Float/double printing uses Rust's shortest
    /// formatting with Java's non-finite names (Java
    /// `Float.toString`/`Double.toString` spellings differ
    /// in integral trailing `.0`; only error messages reach
    /// this form).
    #[must_use]
    pub fn java_to_string(&self) -> String {
        match self {
            Self::None | Self::Null => "null".to_string(),
            Self::Undefined => "undefined".to_string(),
            Self::Str(value) => value.clone(),
            Self::Integer(value) => value.to_string(),
            Self::Float(value) => java_float_to_string(f64::from(*value)),
            Self::Double(value) => java_float_to_string(*value),
            Self::Bool(value) => value.to_string(),
            Self::Register(value) => value
                .name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| format!("register{}", value.number)),
            Self::Constant(value) => format!("constant{}", value.index),
        }
    }
}

/// Java non-finite spellings over Rust shortest formatting
/// (see [`AsmSymbolValue::java_to_string`]).
fn java_float_to_string(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value.is_infinite() {
        if value > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        format!("{value}")
    }
}

/// ActionScript 1-2 P-code parsed symbol (Java
/// `ASMParsedSymbol`).
#[derive(Debug, Clone, PartialEq)]
pub struct ASMParsedSymbol {
    /// Position (Java `pos`, char offset in the source).
    pub pos: i32,
    /// Type (Java `type`, one of the `TYPE_*` constants).
    pub typ: i32,
    /// Value (Java `value`).
    pub value: AsmSymbolValue,
}

impl ASMParsedSymbol {
    /// Type: String (Java `TYPE_STRING`,
    /// `ASMParsedSymbol.java:44`).
    pub const TYPE_STRING: i32 = 1;
    /// Type: Block end (Java `TYPE_BLOCK_END`, `:49`).
    pub const TYPE_BLOCK_END: i32 = 2;
    /// Type: Instruction name (Java `TYPE_INSTRUCTION_NAME`,
    /// `:54`).
    pub const TYPE_INSTRUCTION_NAME: i32 = 3;
    /// Type: Integer (Java `TYPE_INTEGER`, `:59`).
    pub const TYPE_INTEGER: i32 = 4;
    /// Type: Float (Java `TYPE_FLOAT`, `:64`).
    pub const TYPE_FLOAT: i32 = 5;
    /// Type: Boolean (Java `TYPE_BOOLEAN`, `:69`; note the
    /// upstream numbering skips no values — `11` sits
    /// between Float and Identifier as written).
    pub const TYPE_BOOLEAN: i32 = 11;
    /// Type: Identifier (Java `TYPE_IDENTIFIER`, `:74`).
    pub const TYPE_IDENTIFIER: i32 = 6;
    /// Type: End of file (Java `TYPE_EOF`, `:79`).
    pub const TYPE_EOF: i32 = 7;
    /// Type: Label (Java `TYPE_LABEL`, `:84`).
    pub const TYPE_LABEL: i32 = 8;
    /// Type: Comment (Java `TYPE_COMMENT`, `:89`).
    pub const TYPE_COMMENT: i32 = 9;
    /// Type: Block start (Java `TYPE_BLOCK_START`, `:94`).
    pub const TYPE_BLOCK_START: i32 = 10;
    /// Type: Register (Java `TYPE_REGISTER`, `:99`).
    pub const TYPE_REGISTER: i32 = 12;
    /// Type: Constant (Java `TYPE_CONSTANT`, `:104`).
    pub const TYPE_CONSTANT: i32 = 13;
    /// Type: Null (Java `TYPE_NULL`, `:109`).
    pub const TYPE_NULL: i32 = 14;
    /// Type: Undefined (Java `TYPE_UNDEFINED`, `:114`).
    pub const TYPE_UNDEFINED: i32 = 15;
    /// Type: End of line (Java `TYPE_EOL`, `:119`).
    pub const TYPE_EOL: i32 = 16;
    /// Type: Constant literal (Java `TYPE_CONSTANT_LITERAL`,
    /// `:124`; declared upstream, never produced by the
    /// lexer).
    pub const TYPE_CONSTANT_LITERAL: i32 = 17;
    /// Type: Comma (Java `TYPE_COMMA`, `:129`).
    pub const TYPE_COMMA: i32 = 18;
    /// Type: Double (Java `TYPE_DOUBLE`, `:134`).
    pub const TYPE_DOUBLE: i32 = 19;

    /// Constructs a symbol with a value (Java
    /// `(pos, type, value)` constructor,
    /// `ASMParsedSymbol.java:142-146`).
    #[must_use]
    pub fn new(pos: i32, typ: i32, value: AsmSymbolValue) -> Self {
        Self { pos, typ, value }
    }

    /// Constructs a valueless symbol (Java `(pos, type)`
    /// constructor, `:153-156`; `value` stays `null`).
    #[must_use]
    pub fn new_bare(pos: i32, typ: i32) -> Self {
        Self {
            pos,
            typ,
            value: AsmSymbolValue::None,
        }
    }

    /// String value, if any (Java `(String) value` casts at
    /// the parser sites).
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            AsmSymbolValue::Str(value) => Some(value),
            _ => None,
        }
    }

    /// Integer value, if any (Java `(Long) value` casts).
    #[must_use]
    pub const fn as_integer(&self) -> Option<i64> {
        match &self.value {
            AsmSymbolValue::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// Java `toString` (`ASMParsedSymbol.java:158-161`):
    /// `"symbol[type=<type>, value=<value>]"`.
    #[must_use]
    pub fn java_to_string(&self) -> String {
        format!(
            "symbol[type={}, value={}]",
            self.typ,
            self.value.java_to_string()
        )
    }
}

impl std::fmt::Display for ASMParsedSymbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.java_to_string())
    }
}
