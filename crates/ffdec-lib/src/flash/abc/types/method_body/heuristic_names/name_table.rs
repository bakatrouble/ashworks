// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-251 heuristic naming tables: reserved
//! words, the explicit type -> base-name table,
//! and the generic lower-camel / counter-name
//! derivations (split from the engine module
//! for the file-size layout gate).

/// AS3 keywords a heuristic name must never take
/// (candidates colliding here get a numeric
/// suffix instead).
pub(crate) const RESERVED_WORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "dynamic",
    "else",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "function",
    "get",
    "if",
    "import",
    "in",
    "instanceof",
    "interface",
    "internal",
    "is",
    "native",
    "new",
    "null",
    "override",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "set",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
];

/// Explicit type -> base-name table (slice-1
/// decision: irregulars and common display-list
/// value types pinned here; every other type
/// uses the generic lower-camel rule).
pub const TYPE_BASE_NAMES: &[(&str, &str)] = &[
    ("Sprite", "sprite"),
    ("MovieClip", "movieClip"),
    ("TextField", "textField"),
    ("Bitmap", "bitmap"),
    ("BitmapData", "bitmapData"),
    ("Sound", "sound"),
    ("URLRequest", "urlRequest"),
    ("Array", "array"),
    ("Dictionary", "dictionary"),
    ("Object", "object"),
    ("String", "text"),
    ("Function", "func"),
    ("Class", "clazz"),
    ("Event", "event"),
    ("Error", "error"),
    ("Point", "point"),
    ("Rectangle", "rectangle"),
    ("Date", "date"),
    ("Vector", "vector"),
    ("ByteArray", "byteArray"),
    ("XMLList", "xmlList"),
];

/// Lower-camel base name for a type name:
/// last `::`/`.` segment, generics stripped,
/// leading acronym run lowercased
/// (`URLRequest` -> `urlRequest`). `None` when
/// nothing identifier-shaped remains.
#[must_use]
pub fn type_base_name(type_name: &str) -> Option<String> {
    let segment = type_name
        .rsplit("::")
        .next()
        .unwrap_or(type_name)
        .rsplit('.')
        .next()
        .unwrap_or(type_name);
    let segment = segment
        .split('<')
        .next()
        .unwrap_or(segment)
        .trim_end_matches('*');
    if let Some((_, base)) = TYPE_BASE_NAMES.iter().find(|(ty, _)| *ty == segment) {
        return Some((*base).to_string());
    }
    let cleaned: String = segment
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    let first = cleaned.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    // Lowercase the leading uppercase run, keeping
    // its last letter when a lowercase follows
    // (URLRequest -> urlRequest, Bitmap -> bitmap,
    // XML -> xml).
    let chars: Vec<char> = cleaned.chars().collect();
    let run = chars.iter().take_while(|c| c.is_ascii_uppercase()).count();
    let lowered_count = if run == chars.len() {
        run
    } else {
        run.saturating_sub(1).max(1).min(chars.len())
    };
    let out: String = chars
        .iter()
        .enumerate()
        .map(|(index, c)| {
            if index < lowered_count {
                c.to_ascii_lowercase()
            } else {
                *c
            }
        })
        .collect();
    if out.is_empty() { None } else { Some(out) }
}

/// Loop-counter name by nesting/first-init order:
/// `i`, `j`, ..., `z`, `i2`, `j2`, ...
#[must_use]
pub fn counter_name(index: usize) -> String {
    let letters: Vec<char> = ('i'..='z').collect();
    let letter = letters[index % letters.len()];
    let cycle = index / letters.len();
    if cycle == 0 {
        letter.to_string()
    } else {
        format!("{letter}{}", cycle + 1)
    }
}
