//! Minimal JSON value + pretty printer (no serde dependency: this is
//! a dev tool and the output shapes are fixed). Numbers are stored
//! as their decimal text so `u64` fields never lose precision.

use std::fmt::Write as _;

/// One JSON value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `null`
    Null,
    /// `true` / `false`
    Bool(bool),
    /// Number, stored as decimal text.
    Num(String),
    /// String (escaped on render).
    Str(String),
    /// Array.
    Arr(Vec<Value>),
    /// Object with insertion-ordered keys.
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// String value.
    #[must_use]
    pub fn text(value: &str) -> Self {
        Self::Str(value.to_owned())
    }

    /// Unsigned number value (rendered exactly).
    #[must_use]
    pub fn uint(value: u64) -> Self {
        Self::Num(value.to_string())
    }

    /// Signed number value (rendered exactly).
    #[must_use]
    pub fn int(value: i64) -> Self {
        Self::Num(value.to_string())
    }

    /// Optional string (`null` when absent).
    #[must_use]
    pub fn opt_text(value: Option<&str>) -> Self {
        value.map_or(Self::Null, |v| Self::Str(v.to_owned()))
    }

    /// Optional unsigned number (`null` when absent).
    #[must_use]
    pub fn opt_uint(value: Option<u64>) -> Self {
        value.map_or(Self::Null, Self::uint)
    }
}

/// Render pretty JSON (2-space indent, trailing newline).
#[must_use]
pub fn render(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out.push('\n');
    out
}

fn indent(depth: usize, out: &mut String) {
    for _ in 0..depth * 2 {
        out.push(' ');
    }
}

fn write_value(value: &Value, depth: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => out.push_str(n),
        Value::Str(s) => write_string(s, out),
        Value::Arr(items) => write_array(items, depth, out),
        Value::Obj(pairs) => write_object(pairs, depth, out),
    }
}

fn write_array(items: &[Value], depth: usize, out: &mut String) {
    if items.is_empty() {
        out.push_str("[]");
        return;
    }
    out.push_str("[\n");
    for (i, item) in items.iter().enumerate() {
        indent(depth + 1, out);
        write_value(item, depth + 1, out);
        if i + 1 < items.len() {
            out.push(',');
        }
        out.push('\n');
    }
    indent(depth, out);
    out.push(']');
}

fn write_object(pairs: &[(String, Value)], depth: usize, out: &mut String) {
    if pairs.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for (i, (key, value)) in pairs.iter().enumerate() {
        indent(depth + 1, out);
        write_string(key, out);
        out.push_str(": ");
        write_value(value, depth + 1, out);
        if i + 1 < pairs.len() {
            out.push(',');
        }
        out.push('\n');
    }
    indent(depth, out);
    out.push('}');
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        write_char(ch, out);
    }
    out.push('"');
}

fn write_char(ch: char, out: &mut String) {
    match ch {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        c if c.is_control() => {
            let _ = write!(out, "\\u{:04x}", u32::from(c));
        }
        c => out.push(c),
    }
}
