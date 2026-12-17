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
#[allow(
    clippy::struct_excessive_bools,
    reason = "writer mode flags mirror the Java writer state"
)]
pub struct GraphTextWriter {
    buf: String,
    indent_level: usize,
    generated_namespaces: HashMap<String, DottedChain>,
    // Java `generatedNamespaces == null` until
    // `setGeneratedNamespaces` is called.
    generated_namespaces_set: bool,
    measure_suspended: bool,
    suspended_length: usize,
    // NulWriter mode (Java NulWriter subclass): text is counted,
    // not stored; loop stack below is NulWriter.loopStack.
    nul_writer: bool,
    nul_length: usize,
    string_added: bool,
    string_added_stack: Vec<bool>,
    loop_stack: Vec<crate::flash::helpers::loop_with_type::LoopWithType>,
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
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += s.len();
            return self;
        }
        self.buf.push_str(s);
        self
    }

    /// Appends a character (Java `append(char)`).
    pub fn append_char(&mut self, c: char) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += 1;
            return self;
        }
        self.buf.push(c);
        self
    }

    /// Appends an integer in decimal (Java `append(int)`).
    pub fn append_int(&mut self, value: i32) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += value.to_string().len();
            return self;
        }
        let _ = write!(self.buf, "{value}");
        self
    }

    /// Appends a long in decimal (Java `append(long)`).
    pub fn append_long(&mut self, value: i64) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += value.to_string().len();
            return self;
        }
        let _ = write!(self.buf, "{value}");
        self
    }

    /// Appends highlighted text; highlighting is dropped in the
    /// plain core (Java `hilightSpecial`).
    pub fn hilight_special(&mut self, text: &str, _kind: HighlightSpecialType) -> &mut Self {
        if self.nul_writer {
            self.string_added = true;
            self.nul_length += text.len();
            return self;
        }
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
        if self.nul_writer {
            // Java newLine appends through append(): counted.
            self.string_added = true;
            self.nul_length += 1 + 4 * self.indent_level;
            return self;
        }
        self.buf.push('\n');
        for _ in 0..self.indent_level {
            self.buf.push_str("    ");
        }
        self
    }

    /// Constructs a nul writer (Java `new NulWriter()`): discards
    /// text, counts length, tracks the loop stack.
    #[must_use]
    pub fn nul_writer() -> Self {
        Self {
            nul_writer: true,
            ..Self::default()
        }
    }

    /// Whether this writer is in nul mode (Java
    /// `writer instanceof NulWriter`).
    #[must_use]
    pub fn is_nul_writer(&self) -> bool {
        self.nul_writer
    }

    /// Starts a loop on the loop stack (Java
    /// `NulWriter.startLoop`).
    #[allow(
        clippy::expect_used,
        reason = "entry was just pushed above; Java stack cannot be empty here"
    )]
    pub fn start_loop(
        &mut self,
        loop_id: i64,
        loop_type: i32,
    ) -> &mut crate::flash::helpers::loop_with_type::LoopWithType {
        self.loop_stack
            .push(crate::flash::helpers::loop_with_type::LoopWithType::new(
                loop_id, loop_type,
            ));
        self.loop_stack.last_mut().expect("just pushed")
    }

    /// Ends a loop, returning its entry (Java
    /// `NulWriter.endLoop`; Java throws `Error` on id mismatch —
    /// Rust asserts the same condition).
    #[allow(
        clippy::expect_used,
        reason = "Java throws NoSuchElementException on empty loop stack; panic mirrors the throw"
    )]
    pub fn end_loop(
        &mut self,
        loop_id: i64,
    ) -> crate::flash::helpers::loop_with_type::LoopWithType {
        let entry = self
            .loop_stack
            .pop()
            .expect("loop stack underflow (Java: NoSuchElementException)");
        assert_eq!(entry.loop_id, loop_id, "LoopId mismatch");
        entry
    }

    /// Current loop id, or -1 (Java `NulWriter.getLoop`).
    #[must_use]
    pub fn get_loop(&self) -> i64 {
        self.loop_stack.last().map_or(-1, |entry| entry.loop_id)
    }

    /// Current non-switch loop id, or -1 (Java
    /// `NulWriter.getNonSwitchLoop`, loop ported as written).
    #[must_use]
    pub fn get_non_switch_loop(&self) -> i64 {
        use crate::flash::helpers::loop_with_type::LOOP_TYPE_SWITCH;
        if self.loop_stack.is_empty() {
            return -1;
        }
        let mut pos = self.loop_stack.len() - 1;
        let mut entry = &self.loop_stack[pos];
        while pos > 0 && entry.loop_type == LOOP_TYPE_SWITCH {
            pos -= 1;
            entry = &self.loop_stack[pos];
        }
        if entry.loop_type == LOOP_TYPE_SWITCH {
            -1
        } else {
            entry.loop_id
        }
    }

    /// Marks the loop entry with `loop_id` used (Java
    /// `NulWriter.setLoopUsed`).
    pub fn set_loop_used(&mut self, loop_id: i64) {
        if self.loop_stack.is_empty() {
            return;
        }
        let mut pos = self.loop_stack.len() - 1;
        loop {
            let entry = &mut self.loop_stack[pos];
            if entry.loop_id == loop_id {
                entry.used = true;
                return;
            }
            if pos == 0 {
                return;
            }
            pos -= 1;
        }
    }

    /// Creates a mark (Java `NulWriter.mark`).
    pub fn mark(&mut self) {
        self.string_added_stack.push(self.string_added);
        self.string_added = false;
    }

    /// Gets the mark, restoring the stacked flag (Java
    /// `NulWriter.getMark`).
    pub fn get_mark(&mut self) -> bool {
        let result = self.string_added;
        let prev = self.string_added_stack.pop().unwrap_or(false);
        self.string_added = prev || result;
        result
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
        // Java NulWriter.getLength() returns its counted length.
        if self.nul_writer {
            self.nul_length
        } else {
            self.buf.len()
        }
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
        self.generated_namespaces_set = true;
    }

    /// Whether generated namespaces were set
    /// (Java `getGeneratedNamespaces() != null`).
    #[must_use]
    pub fn generated_namespaces_enabled(&self) -> bool {
        self.generated_namespaces_set
    }

    /// Mutable generated namespaces (Java live
    /// map returned by `getGeneratedNamespaces()`).
    pub fn generated_namespaces_mut(&mut self) -> &mut HashMap<String, DottedChain> {
        self.generated_namespaces_set = true;
        &mut self.generated_namespaces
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
