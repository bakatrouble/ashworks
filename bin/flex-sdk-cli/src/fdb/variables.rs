//! Player variable atoms: decode (`DManager.extractVariable` /
//! `extractAtom`) and display formatting
//! (`ExpressionCache.appendVariableValue`, scalar/object subset).
//!
//! Atom wire shape: `word oType | dword flags | value` where value
//! depends on the `k*Type` tag (DMessage): number⇒string,
//! boolean⇒byte, string⇒string, object/namespace⇒ptr (+dword cType,
//! word isFunction, word reserved, string typeName when id != -1),
//! movieclip⇒ptr (+dword cType, dword reserved, string typeName),
//! null/undefined/traits⇒nothing. Variable entries prefix the atom
//! with a NUL-terminated name string.

use crate::fdb::protocol::PayloadReader;
use std::io;

/// `DMessage.k*Type` tags.
pub const K_NUMBER: u16 = 0;
pub const K_BOOLEAN: u16 = 1;
pub const K_STRING: u16 = 2;
pub const K_OBJECT: u16 = 3;
pub const K_MOVIE_CLIP: u16 = 4;
pub const K_NULL: u16 = 5;
pub const K_UNDEFINED: u16 = 6;
pub const K_REFERENCE: u16 = 7;
pub const K_ARRAY: u16 = 8;
pub const K_OBJECT_END: u16 = 9;
pub const K_STRICT_ARRAY: u16 = 10;
pub const K_DATE: u16 = 11;
pub const K_LONG_STRING: u16 = 12;
pub const K_UNSUPPORTED: u16 = 13;
pub const K_RECORD_SET: u16 = 14;
pub const K_XML: u16 = 15;
pub const K_TYPED_OBJECT: u16 = 16;
pub const K_AVM_PLUS_OBJECT: u16 = 17;
pub const K_NAMESPACE: u16 = 18;
pub const K_TRAITS: u16 = 19;

/// Variable attribute bits used by the CLI (`VariableAttribute`).
pub const ATTR_IS_LOCAL: u32 = 0x0000_0020;
pub const ATTR_IS_ARGUMENT: u32 = 0x0001_0000;

/// Decoded atom value.
#[derive(Debug, Clone, PartialEq)]
pub enum AtomValue {
    Number(f64),
    Boolean(bool),
    Str(String),
    /// Object/namespace/movieclip identity (reference prints
    /// `[ClassName id]`).
    Object {
        id: u64,
        type_name: String,
        class_name: String,
        is_function: bool,
    },
    Null,
    Undefined,
    /// Traits marker / any other tag: reference reads no payload.
    Unknown,
}

/// One decoded variable: name + flags + atom.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub name: String,
    pub flags: u32,
    pub value: AtomValue,
}

/// Decode an atom value after its (type, flags) header was read by
/// the caller via [`decode_atom_header`].
pub fn decode_atom_after_header(
    reader: &mut PayloadReader<'_>,
    o_type: u16,
) -> io::Result<AtomValue> {
    Ok(match o_type {
        K_NUMBER => AtomValue::Number(reader.string()?.parse::<f64>().unwrap_or(f64::NAN)),
        K_BOOLEAN => AtomValue::Boolean(reader.byte()? != 0),
        K_STRING => AtomValue::Str(reader.string()?),
        K_OBJECT | K_NAMESPACE => {
            let oid = reader.ptr()?;
            if oid == u64::MAX {
                AtomValue::Object {
                    id: oid,
                    type_name: String::new(),
                    class_name: String::new(),
                    is_function: false,
                }
            } else {
                let ctype = reader.dword()?;
                let is_fnc = reader.word()? != 0;
                let _rsvd = reader.word()?;
                let type_name = reader.string()?;
                AtomValue::Object {
                    id: oid,
                    type_name,
                    class_name: class_name_for(ctype, false),
                    is_function: is_fnc,
                }
            }
        }
        K_MOVIE_CLIP => {
            let oid = reader.ptr()?;
            if oid == u64::MAX {
                AtomValue::Object {
                    id: oid,
                    type_name: String::new(),
                    class_name: String::new(),
                    is_function: false,
                }
            } else {
                let ctype = reader.dword()?;
                let _rsvd = reader.dword()?;
                let type_name = reader.string()?;
                AtomValue::Object {
                    id: oid,
                    type_name,
                    class_name: class_name_for(ctype, true),
                    is_function: false,
                }
            }
        }
        K_NULL => AtomValue::Null,
        K_UNDEFINED => AtomValue::Undefined,
        _ => AtomValue::Unknown,
    })
}

/// Read `word oType | dword flags` then the atom value.
pub fn decode_atom(reader: &mut PayloadReader<'_>) -> io::Result<(u32, AtomValue)> {
    let o_type = reader.word()?;
    let flags = reader.dword()?;
    Ok((flags, decode_atom_after_header(reader, o_type)?))
}

/// Read a full `name\0 | atom` variable entry.
pub fn decode_variable(reader: &mut PayloadReader<'_>) -> io::Result<Variable> {
    let name = reader.string()?;
    let (flags, value) = decode_atom(reader)?;
    Ok(Variable { name, flags, value })
}

/// Read a register atom (`extractRegister`: word type, no flags,
/// name `$<n>`).
pub fn decode_register(reader: &mut PayloadReader<'_>, number: u32) -> io::Result<Variable> {
    let o_type = reader.word()?;
    let value = decode_atom_after_header(reader, o_type)?;
    Ok(Variable {
        name: format!("${number}"),
        flags: 0,
        value,
    })
}

/// Minimal `DVariable.classNameFor` port: known cType tags only;
/// the reference resolves the rest through its class table.
fn class_name_for(c_type: u32, _movie_clip: bool) -> String {
    match c_type {
        0 => "Object".to_string(),
        1 => "Array".to_string(),
        _ => String::new(),
    }
}

/// Format one atom the way `appendVariableValue` does for the
/// scalar/object cases (subset: exceptions, getters/setters and
/// class-hierarchy suffixes need DValue state we do not keep).
#[must_use]
pub fn format_value(value: &AtomValue) -> String {
    match value {
        AtomValue::Number(number) => {
            if number.fract() == 0.0 && number.is_finite() && *number >= 0.0 && *number < 9.3e18 {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "range-checked by the guard above"
                )]
                let long_value = *number as i64;
                format!("{long_value} (0x{long_value:x})")
            } else {
                format!("{number}")
            }
        }
        AtomValue::Boolean(flag) => if *flag { "true" } else { "false" }.to_string(),
        AtomValue::Str(text) => {
            if text.contains('"') && !text.contains('\'') {
                format!("'{text}'")
            } else {
                format!("\"{text}\"")
            }
        }
        AtomValue::Object {
            id,
            type_name,
            class_name,
            is_function,
        } => {
            if *is_function {
                let base = type_name.rsplit("::").next().unwrap_or(type_name);
                let _ = base;
                return format!("[function {id}]");
            }
            let mut text = format!("[{class_name} {id}]");
            if !type_name.is_empty() && type_name != class_name && !class_name.is_empty() {
                let short = type_name.split('@').next().unwrap_or(type_name);
                text = format!("[{class_name} {id}, class='{short}']");
            }
            text
        }
        AtomValue::Null => "null".to_string(),
        AtomValue::Undefined => "undefined".to_string(),
        AtomValue::Unknown => "<unknown>".to_string(),
    }
}

/// `name = value` line (`appendVariable`).
#[must_use]
pub fn format_variable(variable: &Variable) -> String {
    format!("{} = {}", variable.name, format_value(&variable.value))
}

/// Decode an `InFrame` response: registers, then frame variables
/// split by the `$arguments` / `$scopechain` markers.
pub(crate) fn decode_frame_pub(
    reader: &mut PayloadReader<'_>,
) -> std::io::Result<(Vec<Variable>, Vec<Variable>)> {
    let depth = i64::from(reader.dword()?);
    if depth > -1 {
        let count = reader.dword()?;
        for index in 1..=count {
            let _ = decode_register(reader, index)?;
        }
    }
    let mut arguments = Vec::new();
    let mut locals = Vec::new();
    let mut section = 0u8; // 0 locals, 1 arguments, 2 scopechain
    let mut first = true;
    while reader.remaining() > 0 {
        let _frame_id = reader.ptr()?;
        let variable = decode_variable(reader)?;
        if first {
            first = false;
            continue; // frame value itself, trashed by the reference
        }
        match variable.name.as_str() {
            "$arguments" => section = 1,
            "$scopechain" => section = 2,
            _ => match section {
                0 => {
                    if variable.flags & ATTR_IS_LOCAL != 0 {
                        locals.push(variable);
                    }
                }
                1 => arguments.push(variable),
                _ => {}
            },
        }
    }
    Ok((arguments, locals))
}

/// Scalar literal → (typeName, value-text) for `OutSetVariable`.
pub(crate) fn scalar_literal(rhs: &str) -> (&'static str, String) {
    let trimmed = rhs.trim();
    if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        ("string", trimmed[1..trimmed.len() - 1].to_string())
    } else if trimmed == "true" || trimmed == "false" {
        ("boolean", trimmed.to_string())
    } else {
        ("number", trimmed.to_string())
    }
}
