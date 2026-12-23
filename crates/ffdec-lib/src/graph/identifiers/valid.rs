// SPDX-License-Identifier: LGPL-3.0-or-later
//! Validity checks (Java `IdentifiersDeobfuscation`
//! statics: `isValidName` :546, `isValidNameWithDot`
//! :509, `isValidNameWithSlash` / `isValidSlashPath`
//! :454-499, `isReservedWord` :277, `isReservedWord2`
//! :297, embed-name suggestion :223, sequential
//! suggestion assignment :248).

use super::{
    RESERVED_WORDS_AS2, RESERVED_WORDS_AS3, RESERVED_WORDS_AS3_2, SAFE_CLASS_PREFIX,
    SAFE_PACKAGE_PREFIX, SAFE_STRING_PREFIX, auto_deobfuscate_identifiers,
};

fn contains_safe_prefix(text: &str) -> bool {
    text.contains(SAFE_STRING_PREFIX)
        || text.contains(SAFE_PACKAGE_PREFIX)
        || text.contains(SAFE_CLASS_PREFIX)
}

fn starts_with_safe_prefix(text: &str) -> bool {
    text.starts_with(SAFE_STRING_PREFIX)
        || text.starts_with(SAFE_PACKAGE_PREFIX)
        || text.starts_with(SAFE_CLASS_PREFIX)
}

/// First-character validity (Java
/// `VALID_FIRST_CHARACTERS` categories; Rust
/// alphabetic approximates Lu/Ll/Lt/Lm/Lo —
// documented approximation in the module doc).
fn is_valid_first_char(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}

/// Next-character validity (Java
/// `VALID_NEXT_CHARACTERS`; combining marks
/// excluded by the documented approximation).
fn is_valid_next_char(c: char) -> bool {
    is_valid_first_char(c) || c.is_numeric()
}

/// Whole-string Unicode identifier test (Java
/// `IDENTIFIER_PATTERN`; subsumes the ASCII fast
/// pattern).
fn matches_identifier_pattern(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if is_valid_first_char(first) => {}
        _ => return false,
    }
    chars.all(is_valid_next_char)
}

/// Whether the string is a reserved word in the
/// given dialect (Java `isReservedWord`, :277).
#[must_use]
pub fn is_reserved_word(text: &str, as3: bool) -> bool {
    let words = if as3 {
        RESERVED_WORDS_AS3
    } else {
        RESERVED_WORDS_AS2
    };
    let trimmed = text.trim();
    words.contains(&trimmed)
}

/// Whether the string is in the second AS3
/// reserved list (Java `isReservedWord2`, :297).
#[must_use]
pub fn is_reserved_word2(text: &str) -> bool {
    let trimmed = text.trim();
    RESERVED_WORDS_AS3_2.contains(&trimmed)
}

/// Checks if the string is a valid name (Java
/// `isValidName`, :546).
#[must_use]
pub fn is_valid_name(as3: bool, text: &str, exceptions: &[&str]) -> bool {
    if auto_deobfuscate_identifiers() && starts_with_safe_prefix(text) {
        return false;
    }
    if exceptions.contains(&text) {
        return true;
    }
    if is_reserved_word(text, as3) {
        return false;
    }
    matches_identifier_pattern(text)
}

/// Checks if the string is a valid dotted name
/// (Java `isValidNameWithDot`, :509).
#[must_use]
pub fn is_valid_name_with_dot(as3: bool, text: &str, exceptions: &[&str]) -> bool {
    if exceptions.contains(&text) {
        return true;
    }
    if is_reserved_word(text, as3) {
        return false;
    }
    if auto_deobfuscate_identifiers() && contains_safe_prefix(text) {
        return false;
    }
    !text.is_empty() && text.split('.').all(matches_identifier_pattern)
}

/// Java `String.split("/")` for the slash-path
/// test (`:455`): trailing empty parts dropped.
fn java_split_slash(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split('/').collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

fn is_valid_slash_path(text: &str, exceptions: &[&str]) -> bool {
    let parts = java_split_slash(text);
    if text.is_empty() {
        return false;
    }
    for (index, part) in parts.iter().enumerate() {
        if index == 0 && part.is_empty() {
            continue;
        }
        if part.is_empty() && index + 1 < parts.len() {
            return false;
        }
        if *part == ".." {
            continue;
        }
        if !is_valid_name(false, part, exceptions) {
            return false;
        }
    }
    true
}

/// Checks if the string is a valid name with
/// slash/colon path (Java `isValidNameWithSlash`,
/// :484).
#[must_use]
pub fn is_valid_name_with_slash(text: &str, exceptions: &[&str]) -> bool {
    if text.contains(':') {
        let mut path_var = text.split(':');
        let Some(first) = path_var.next() else {
            return false;
        };
        if !is_valid_slash_path(first, exceptions) {
            return false;
        }
        return path_var.all(|part| is_valid_name(false, part, exceptions));
    }
    is_valid_name(false, text, exceptions)
}

/// Suggests a legal AS3 identifier for ASC/Flex
/// embed `stem$md5-int` names (Java
/// `suggestEmbedDollarHyphenReplacement`, :223;
/// pattern `^([A-Za-z_][A-Za-z0-9_]*)\$[0-9a-fA-F]+-[0-9]+(ByteArray)?$`
/// evaluated by hand).
#[must_use]
pub fn suggest_embed_dollar_hyphen_replacement(text: &str) -> Option<String> {
    let (stem, rest) = text.split_once('$')?;
    if stem.is_empty()
        || !stem.chars().enumerate().all(|(index, c)| {
            c.is_ascii_alphabetic() || c == '_' || (index > 0 && c.is_ascii_digit())
        })
    {
        return None;
    }
    let (hex, tail) = rest.split_once('-')?;
    if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = tail.strip_suffix("ByteArray").unwrap_or(tail);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if tail.ends_with("ByteArray") {
        Some(format!("{stem}_ByteArray"))
    } else {
        Some(stem.to_string())
    }
}

fn map_contains_value(map: &[(String, String)], value: &str) -> bool {
    map.iter().any(|(_, entry_value)| entry_value == value)
}

fn map_contains_key(map: &[(String, String)], key: &str) -> bool {
    map.iter().any(|(entry_key, _)| entry_key == key)
}

/// Picks a unique printable replacement for an
/// invalid identifier (Java
/// `assignDeobfuscatedIdentifier`, :248).
#[must_use]
pub fn assign_deobfuscated_identifier(
    text: &str,
    map: &[(String, String)],
    fallback_prefix: &str,
) -> String {
    if let Some(suggested) = suggest_embed_dollar_hyphen_replacement(text) {
        if is_valid_name(true, &suggested, &[])
            && !is_reserved_word(&suggested, true)
            && !is_reserved_word2(&suggested)
            && !map_contains_value(map, &suggested)
            && !map_contains_key(map, &suggested)
        {
            return suggested;
        }
        for n in 2..1000 {
            let candidate = format!("{suggested}_{n}");
            if is_valid_name(true, &candidate, &[])
                && !map_contains_value(map, &candidate)
                && !map_contains_key(map, &candidate)
            {
                return candidate;
            }
        }
    }
    format!("{fallback_prefix}{}", map.len())
}
