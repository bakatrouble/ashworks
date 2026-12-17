// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/parser/ActionParseException.java`
//! (with its `flash/ParseException.java` base state), carried
//! in the `pcode` module because the lexer/parser are its
//! only consumers in this port so far (mapping recorded in
//! the port map; the Java file lives one package up).
//!
//! Java messages (the `super(...)` text): two-arg ctor
//! `"<text> on line <line>"` (`ParseException.java:44-50`);
//! three-arg ctor appends the line clause only when
//! `line != -1` (`ParseException.java:59-66`).

use std::fmt;

/// Action parse exception (Java `ActionParseException`
/// extends `ParseException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionParseException {
    /// Line number (Java `ParseException.line`, `long`).
    pub line: i64,
    /// Position in the source, `-1` when unknown (Java
    /// `ParseException.position`).
    pub position: i64,
    /// Error text without the line suffix (Java
    /// `ParseException.text`).
    pub text: String,
    /// Full exception message (Java `super(message)` text).
    pub message: String,
}

impl ActionParseException {
    /// Constructs from text and line (Java
    /// `(text, line)` constructor,
    /// `ActionParseException.java:33-35`).
    #[must_use]
    pub fn new(text: impl Into<String>, line: i64) -> Self {
        let text = text.into();
        Self {
            line,
            position: -1,
            message: format!("{text} on line {line}"),
            text,
        }
    }

    /// Constructs from text, line and position (Java
    /// `(text, line, position)` constructor,
    /// `ActionParseException.java:43-45`); the message
    /// omits the line clause when `line == -1` (Java
    /// `ParseException.java:61`).
    #[must_use]
    pub fn with_position(text: impl Into<String>, line: i64, position: i64) -> Self {
        let text = text.into();
        let message = if line == -1 {
            text.clone()
        } else {
            format!("{text} on line {line}")
        };
        Self {
            line,
            position,
            text,
            message,
        }
    }
}

impl fmt::Display for ActionParseException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ActionParseException {}
