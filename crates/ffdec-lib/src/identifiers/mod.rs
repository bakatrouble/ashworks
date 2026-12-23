// SPDX-License-Identifier: LGPL-3.0-or-later
//! Identifier validity/print/escape data (Java
//! `IdentifiersDeobfuscation` statics): reserved-word
//! tables, safe prefixes and the shipped-default
//! Configuration stand-ins. The rename machinery
//! stays in `flash::identifiers_deobfuscation`; the
//! graph-token append machinery stays in
//! `graph::identifiers_print`.

pub mod escape;
pub mod natural_compare;
pub mod print;
pub mod string_escape;
pub mod valid;

/// Prefix for safe string identifiers (Java
/// `SAFE_STRING_PREFIX`, IdentifiersDeobfuscation.java:59).
pub const SAFE_STRING_PREFIX: &str = "_SafeStr_";

/// Prefix for safe package identifiers (Java
/// `SAFE_PACKAGE_PREFIX`, :64).
pub const SAFE_PACKAGE_PREFIX: &str = "_SafePkg_";

/// Prefix for safe class identifiers (Java
/// `SAFE_CLASS_PREFIX`, :69).
pub const SAFE_CLASS_PREFIX: &str = "_SafeCls_";

/// Valid first characters pattern text (Java
/// `VALID_FIRST_CHARACTERS`, :111).
pub const VALID_FIRST_CHARACTERS: &str = "\\p{Lu}\\p{Ll}\\p{Lt}\\p{Lm}\\p{Lo}_$";

/// Valid next characters pattern text (Java
/// `VALID_NEXT_CHARACTERS`, :116).
pub const VALID_NEXT_CHARACTERS: &str =
    "\\p{Lu}\\p{Ll}\\p{Lt}\\p{Lm}\\p{Lo}_$\\p{Nl}\\p{Mn}\\p{Mc}\\p{Nd}\\p{Pc}";

/// Random name generator characters (Java
/// `FOO_CHARACTERS`, :141).
pub const FOO_CHARACTERS: &str = "bcdfghjklmnpqrstvwz";

/// Random name generator join characters (Java
/// `FOO_JOIN_CHARACTERS`, :146).
pub const FOO_JOIN_CHARACTERS: &str = "aeiouy";

/// Reserved words in AS2 (Java
/// `reservedWordsAS2`, :152-181; `add`/`it`/
/// `super`/`this` commented out upstream).
pub const RESERVED_WORDS_AS2: &[&str] = &[
    "and",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "delete",
    "do",
    "dynamic",
    "each",
    "else",
    "eq",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "ge",
    "get",
    "gt",
    "if",
    "ifFrameLoaded",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "intrinsic",
    "le",
    "ne",
    "new",
    "not",
    "null",
    "on",
    "onClipEvent",
    "or",
    "private",
    "public",
    "return",
    "set",
    "static",
    "switch",
    "tellTarget",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
];

/// Reserved words in AS3 (Java
/// `reservedWordsAS3`, :187-196; `to` commented
/// out upstream).
pub const RESERVED_WORDS_AS3: &[&str] = &[
    "as",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "internal",
    "is",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "use",
    "var",
    "void",
    "while",
    "with",
];

/// Second AS3 reserved list (Java
/// `reservedWordsAS3_2`, :201-206; `void`
/// commented out upstream, duplicates kept).
pub const RESERVED_WORDS_AS3_2: &[&str] = &[
    "as",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "each",
    "else",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "get",
    "if",
    "implements",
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
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "use",
    "var",
    "while",
    "with",
    "dynamic",
    "default",
    "final",
    "in",
    "static",
];

/// Syntactic keywords (Java `syntacticKeywordsAS3`, :212).
pub const SYNTACTIC_KEYWORDS_AS3: &[&str] = &[
    "each",
    "get",
    "set",
    "namespace",
    "include",
    "dynamic",
    "final",
    "native",
    "override",
    "static",
];

/// Default random-name size (Java
/// `DEFAULT_FOO_SIZE`, :86).
pub const DEFAULT_FOO_SIZE: i32 = 10;

/// Shipped default of `Configuration.autoDeobfuscateIdentifiers`
/// (false, Configuration.java:1181-1183).
#[must_use]
pub const fn auto_deobfuscate_identifiers() -> bool {
    false
}

/// Shipped default of `Configuration.limitSameChars`
/// (20, Configuration.java:747).
#[must_use]
pub const fn limit_same_chars() -> i32 {
    20
}
