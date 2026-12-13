//! Schema lookup, error shape, and Java numeric decoding for the strict
//! walker. Rule citations live on the items themselves.

use super::schema;

/// `ConfigurationBuffer.isChildConfig` (`ConfigurationBuffer.java:620-623`).
pub(super) fn is_child_config(fullname: &str) -> bool {
    schema::CHILD_CONFIGS
        .iter()
        .any(|(name, _)| *name == fullname)
}

/// `ConfigurationBuffer.isValidVar`/`getVarArgCount`/`getVarArgName`
/// (`ConfigurationBuffer.java:613-634`, `:600-611`). Returns
/// `(arg_count, arg_names, arg_types)`.
pub(super) fn lookup(fullname: &str) -> Option<(i32, &[&str], &[&str])> {
    schema::SCHEMA
        .iter()
        .find(|(name, _, _, _)| *name == fullname)
        .map(|(_, count, names, types)| (*count, *names, *types))
}

/// One strict rejection: reference `{path}({line}): Error: {body}` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrictError {
    /// Source line (1-based). `None` for whole-file errors (empty input).
    pub line: Option<u32>,
    /// Reference message body (no `Error:` prefix, no source).
    pub body: String,
    /// Offending source line (reference excerpt).
    pub excerpt: Option<String>,
}

impl StrictError {
    pub(crate) fn at(text: &str, line: u32, body: String) -> Self {
        let excerpt = text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .map(str::to_string);
        Self {
            line: Some(line),
            body,
            excerpt,
        }
    }

    /// Render against a display path (`<WORKDIR>/bad.xml`).
    #[must_use]
    pub fn to_reference_line(&self, path: &str) -> String {
        match (self.line, &self.excerpt) {
            (Some(line), Some(excerpt)) => {
                format!("{path}({line}): Error: {}\n\n{excerpt}\n", self.body)
            }
            _ => format!("{path}: Error: {}\n", self.body),
        }
    }
}

/// Value kind for single-arg vars (`ConfigurationBuffer.buildArgList`,
/// `ConfigurationBuffer.java:974-1027`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Bool,
    Int,
    Long,
    Str,
}

impl Kind {
    pub(super) fn from_schema(name: &str) -> Self {
        match name {
            "Bool" => Kind::Bool,
            "Int" => Kind::Int,
            "Long" => Kind::Long,
            _ => Kind::Str,
        }
    }
}

/// Java `Integer.decode` / `Long.decode` (`ConfigurationBuffer.java:985,998`):
/// optional sign, then `0x`/`0X`/`#` hex, `0` octal, or decimal.
pub(super) fn decode(value: &str) -> Option<i128> {
    let s = value.trim();
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let (radix, digits) =
        if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            (16, r)
        } else if let Some(r) = rest.strip_prefix('#') {
            (16, r)
        } else if rest.len() > 1 && rest.starts_with('0') {
            (8, &rest[1..])
        } else {
            (10, rest)
        };
    if digits.is_empty() {
        return None;
    }
    let magnitude = i128::from_str_radix(digits, radix).ok()?;
    Some(if negative { -magnitude } else { magnitude })
}
