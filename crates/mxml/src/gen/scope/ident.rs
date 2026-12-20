//! AS3 identifier validation (`TextParser.isValidIdentifier`).

/// `TextParser.isValidIdentifier` port: non-empty, Java-identifier
/// first/rest chars, and not an AS3 reserved word (`StandardDefs`).
/// ASCII ids use `[A-Za-z_$]` / `[A-Za-z0-9_$]`; non-ASCII letters fall
/// back to `is_alphabetic` / `is_alphanumeric` (the Java
/// `isJavaIdentifierStart` / `isJavaIdentifierPart` approximation).
#[must_use]
pub fn is_valid_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first == '_' || first == '$' || first.is_alphabetic()) {
        return false;
    }
    if !chars.all(|c| c == '_' || c == '$' || c.is_alphanumeric()) {
        return false;
    }
    !is_reserved_word(id)
}

/// `TextParser.isValidStateIdentifier` (`TextParser.java:1108-1130`):
/// every char must be a Java identifier char (no first-char rule, so a
/// leading digit passes) and the name must be a valid XML name
/// (`XMLChar.isValidName`) — the empty string fails the XML-name leg.
/// Reserved words pass (`"class"` is a legal state name).
#[must_use]
pub fn is_valid_state_identifier(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c == '_' || c == '$' || c == ':' || c.is_alphanumeric())
        && {
            let mut chars = id.chars();
            let first = chars.next().unwrap_or('\0');
            (first == '_' || first == ':' || first.is_alphabetic())
                && chars
                    .all(|c| c == '-' || c == '.' || c.is_alphanumeric() || c == '_' || c == ':')
        }
}

/// `StandardDefs.as3ReservedWords` (the exact 45-word set).
fn is_reserved_word(id: &str) -> bool {
    matches!(
        id,
        "as" | "break"
            | "case"
            | "catch"
            | "class"
            | "continue"
            | "default"
            | "do"
            | "else"
            | "extends"
            | "false"
            | "final"
            | "finally"
            | "for"
            | "function"
            | "goto"
            | "if"
            | "implements"
            | "import"
            | "in"
            | "include"
            | "instanceof"
            | "interface"
            | "is"
            | "namespace"
            | "new"
            | "null"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "static"
            | "super"
            | "switch"
            | "synchronized"
            | "this"
            | "throw"
            | "transient"
            | "true"
            | "try"
            | "typeof"
            | "use"
            | "var"
            | "void"
            | "volatile"
            | "while"
            | "with"
    )
}
