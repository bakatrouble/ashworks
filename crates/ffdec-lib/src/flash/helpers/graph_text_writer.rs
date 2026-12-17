// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.flash.helpers.GraphTextWriter`.
//!
//! Java: an abstract writer (subclasses: highlighted/plain) with
//! offset/highlight bookkeeping, indentation, block wrapping and
//! generated-namespace tracking. This slice ports the plain-text
//! core the graph model items print through (`append`, `indent`,
//! `new_line`, `hilight_special`); the highlight-offset machinery,
//! `CodeFormatting` integration and namespace generation land with
//! the `GraphTargetItem.appendCommands/appendBlock` slice. Highlight
//! spans are therefore dropped (text kept), which is behavior-equal
//! for plain-text output; see the file map (status PARTIAL).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::flash::helpers::hilight::highlight_special_type::HighlightSpecialType;
use crate::graph::dotted_chain::DottedChain;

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
    generated_namespaces: HashMap<String, DottedChain>,
    measure_suspended: bool,
    suspended_length: usize,
}

impl GraphTextWriter {
    /// Constructs an empty writer (Java `StringBuilderTextWriter`
    /// with default formatting).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends text (Java `append(String)`).
    pub fn append(&mut self, s: &str) -> &mut Self {
        self.buf.push_str(s);
        self
    }

    /// Appends a character (Java `append(char)`).
    pub fn append_char(&mut self, c: char) -> &mut Self {
        self.buf.push(c);
        self
    }

    /// Appends an integer in decimal (Java `append(int)`).
    pub fn append_int(&mut self, value: i32) -> &mut Self {
        let _ = write!(self.buf, "{value}");
        self
    }

    /// Appends a long in decimal (Java `append(long)`).
    pub fn append_long(&mut self, value: i64) -> &mut Self {
        let _ = write!(self.buf, "{value}");
        self
    }

    /// Appends highlighted text; highlighting is dropped in the
    /// plain core (Java `hilightSpecial`).
    pub fn hilight_special(&mut self, text: &str, _kind: HighlightSpecialType) -> &mut Self {
        self.buf.push_str(text);
        self
    }

    /// Appends highlighted text carrying a string special value;
    /// the value is dropped in the plain core (Java
    /// `hilightSpecial(String, HighlightSpecialType, String)`).
    pub fn hilight_special_with_value(
        &mut self,
        text: &str,
        kind: HighlightSpecialType,
        _special_value: &str,
    ) -> &mut Self {
        self.hilight_special(text, kind)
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

    /// Appends a single space (Java `space()`).
    pub fn space(&mut self) -> &mut Self {
        self.buf.push(' ');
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

    /// Suspends length measurement (Java `suspendMeasure()`).
    pub fn suspend_measure(&mut self) {
        self.measure_suspended = true;
        self.suspended_length = self.buf.len();
    }

    /// Continues length measurement (Java `continueMeasure()`).
    pub fn continue_measure(&mut self) {
        self.measure_suspended = false;
        self.suspended_length = self.buf.len();
    }

    /// Whether measurement is suspended.
    #[must_use]
    pub fn is_measure_suspended(&self) -> bool {
        self.measure_suspended
    }

    /// Length captured at suspend time (0 when not suspended).
    #[must_use]
    pub fn suspended_length(&self) -> usize {
        self.suspended_length
    }

    /// Generated namespaces by uri (Java `getGeneratedNamespaces()`).
    #[must_use]
    pub fn generated_namespaces(&self) -> &HashMap<String, DottedChain> {
        &self.generated_namespaces
    }

    /// Sets generated namespaces (Java `setGeneratedNamespaces`).
    pub fn set_generated_namespaces(&mut self, namespaces: HashMap<String, DottedChain>) {
        self.generated_namespaces = namespaces;
    }

    /// Generated namespace for a uri (Java
    /// `getGeneratedNamespace(String)`).
    #[must_use]
    pub fn generated_namespace(&self, uri: &str) -> Option<&DottedChain> {
        self.generated_namespaces.get(uri)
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
