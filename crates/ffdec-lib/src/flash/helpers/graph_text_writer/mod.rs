// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.flash.helpers.GraphTextWriter`.
//!
//! Java: an abstract writer (subclasses: highlighted/plain) with
//! offset/highlight bookkeeping, indentation, block wrapping and
//! generated-namespace tracking. This port keeps only the
//! plain-text core the graph model items print through
//! (`append`, `indent`, `new_line`): highlight span recording
//! is dropped (no production reader), and generated
//! namespaces live on `LocalData` as print context.

mod hooks;

/// Trait instance initializer (Java `TRAIT_INSTANCE_INITIALIZER`).
pub const TRAIT_INSTANCE_INITIALIZER: i32 = -1;
/// Trait class initializer (Java `TRAIT_CLASS_INITIALIZER`).
pub const TRAIT_CLASS_INITIALIZER: i32 = -2;
/// Trait script initializer (Java `TRAIT_SCRIPT_INITIALIZER`).
pub const TRAIT_SCRIPT_INITIALIZER: i32 = -3;
/// Trait unknown (Java `TRAIT_UNKNOWN`).
pub const TRAIT_UNKNOWN: i32 = -4;

/// Plain-text graph text writer (Java `GraphTextWriter` core).
#[derive(Debug, Default)]
pub struct GraphTextWriter {
    buf: String,
    indent_level: usize,
}

impl GraphTextWriter {
    /// Constructs an empty writer (Java `StringBuilderTextWriter`
    /// with default formatting).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Increases indentation (Java `indent()`).
    pub fn indent(&mut self) -> &mut Self {
        self.indent_level += 1;
        self
    }

    /// Decreases indentation (Java `unindent()`).
    pub fn unindent(&mut self) -> &mut Self {
        self.indent_level = self.indent_level.saturating_sub(1);
        self
    }

    /// Writes a newline plus current indentation (Java `newLine()`).
    pub fn new_line(&mut self) -> &mut Self {
        self.buf.push('\n');
        for _ in 0..self.indent_level {
            self.buf.push_str("    ");
        }
        self
    }

    /// Appends `{`, newline, indent (Java `startBlock()` core).
    pub fn start_block(&mut self) -> &mut Self {
        self.append("{");
        self.indent();
        self.new_line();
        self
    }

    /// Unindents, newline, appends `}` (Java `endBlock()` core).
    pub fn end_block(&mut self) -> &mut Self {
        self.unindent();
        self.new_line();
        self.append("}");
        self
    }

    /// Current output length (Java `getLength()`).
    #[must_use]
    pub fn get_length(&self) -> usize {
        self.buf.len()
    }

    /// Current indent level (Java `getIndent()`).
    #[must_use]
    pub fn get_indent(&self) -> usize {
        self.indent_level
    }

    /// The written text (Java `toString()`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.buf
    }

    /// Consumes the writer, returning the written text.
    #[must_use]
    pub fn into_string(self) -> String {
        self.buf
    }
}

impl std::fmt::Display for GraphTextWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.buf)
    }
}
